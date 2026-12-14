# Netflix 登入與播放租約（lead 管理）

本檔不含任何 credential。任何角色都不讀、不印、不複製 `~/.config/nfplay/cookies.json`。nfplay 與 nfview 自己會讀這個檔。

## 登入狀態

| 項目 | 值 |
|---|---|
| 狀態 | 有效 |
| 最後檢查 | 2026-12-14 09:15（lead） |
| 檢查方式 | `./target/release/nfplay probe 81205851`。只取 manifest，不取 license，不占播放名額。輸出有 `movieId` 就是有效。 |
| 檢查結果 | `movieId 81205851 duration 4431218`（09:15，main 的 nfplay 含 G7-NET） |

登入無效時，由 lead 開 pane 讓使用者執行 `nfplay login`。其他角色不要自己登入。

## 測試用 title id

- 81205851（之前 POC 用過，有 zh-Hant 字幕，1080p）
- 83132062（之前 POC 用過）

## 租約

| 持有者（Task ID） | pane | 開始時間 |
|---|---|---|
| 以 `tools/nflease.py status` 為準。09:18 E123 後暫停，等使用者回覆（見 `handoff/NETFLIX-E123-qa.md`） | — | — |

## 申請方式

從 2026-12-14 09:25 起，使用者要求：license 只由 lead 發放，同一時間只能 1 個。這條規則由 `tools/nflease.py` 與 Bash hook 強制執行。

1. 要播 Netflix 的角色送出：`herdr agent prompt w1A:p8 "NETFLIX 申請 <TaskID>，見 <交接單>"`。
2. lead 用 probe 確認登入有效。
3. lead 執行 `tools/nflease.py grant <TaskID> <角色>`。工具通知持有者。已經有人持有時，工具拒絕。
4. 持有者用下面的指令播放。一次一部：

   ```
   <主 tree>/tools/nflease.py run -- <主 tree>/tools/headless.sh <nfplay 或 nfplay-rc> play <title id>
   ```

5. 播完後，確認輸出有 `license released`。
6. 持有者執行 `tools/nflease.py return <說明>`。工具通知 lead。
7. 出現 E123 時，持有者停止播放並通知 lead。lead 執行 `tools/nflease.py revoke E123`，並通知 coordinator。

`nflease.py run` 在下列情況拒絕執行：

- 呼叫的 pane 不是持有者。
- 另一個播放正在執行。
- 上一次播放結束不到 300 秒。E123 是在上一個 license 釋放後 0～2 分鐘內出現的。

其他規則：

- Bash hook 擋下沒有經過 `nflease.py run` 的 `nfplay play`。`nfplay probe` 不取 license，不受限制。
- 查狀態：`tools/nflease.py status`。狀態存在 `~/.local/state/nfplay/lease.json`。
- 只有 lead 能執行 `grant` 與 `revoke`。

目前只有 qa 可以播 Netflix（AGENTS.md）。使用者已同意 qa 播放（2026-12-14，USER-REQUESTS B3）。swe 不申請租約。

## 2026-12-14 10:31 租約（lead）

- coordinator 轉達使用者要求：確認 license 是否可取得。
- 10:31 lead 執行 `nfplay probe 81205851`：`movieId 81205851 duration 4431218`，登入有效。
- 10:31:57 `nflease.py grant G7-NET2 qa`（w1A:pD）。只播 1 次：81205851，license ok 後約 10 秒按 q，確認 `license released`，然後 return。
- 成功時，其他 5 次（G7-NET2、G7-NET3、G7-NET 條件 2、rc.1 的 DEF-EXIT-SEGV 2、DEF-CTRLC-UAF 1、2）等使用者答覆再排。
- E123 時 revoke，回報 coordinator。
- 10:3x qa 回報：收到「僅 1 次」之前，已按第一則核准啟動 6 次的腳本。第 1 次（site ok 前 Ctrl-C）已跑完，印 `interrupted before license`，結束碼 130，沒有送出 license 請求。之後 qa 停止腳本。lead 接受：這次沒有取得 license，不影響 E123 的確認。核准的 1 次播放在 300 秒間隔後（約 10:37:20）開始。
- 10:37:42 qa 歸還租約：核准的 1 次播放（81205851）取得 license，按 q 結束，log 有 `license released`。E123 沒有再出現，license 可以取得。其他 5 次驗收等使用者答覆，lead 收到 coordinator 轉達後再 grant。
