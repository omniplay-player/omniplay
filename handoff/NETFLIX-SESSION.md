# Netflix 登入與播放租約（lead 管理）

本檔不含任何 credential。任何角色都不讀、不印、不複製 `~/.config/nfplay/cookies.json`。nfplay 與 nfview 自己會讀這個檔。

## 登入狀態

| 項目 | 值 |
|---|---|
| 狀態 | 有效 |
| 最後檢查 | 2026-12-14 08:40（lead） |
| 檢查方式 | `./target/release/nfplay probe 81205851`。只取 manifest，不取 license，不占播放名額。輸出有 `movieId` 就是有效。 |
| 檢查結果 | `movieId 81205851 duration 4431218`，結束碼 0 |

登入無效時，由 lead 開 pane 讓使用者執行 `nfplay login`。其他角色不要自己登入。

## 測試用 title id

- 81205851（之前 POC 用過，有 zh-Hant 字幕，1080p）
- 83132062（之前 POC 用過）

## 租約

| 持有者（Task ID） | pane | 開始時間 |
|---|---|---|
| 無 | | |

## 申請方式

1. 要播 Netflix 的角色送出：`herdr agent prompt w1A:p8 "NETFLIX 申請 <TaskID>，見 <交接單>"`。
2. 同一時間只發一個租約。lead 先用上面的檢查方式確認登入有效，再回覆「NETFLIX 核准 <TaskID>」，並更新本檔的租約表。
3. 只能在收到核准後播放。Netflix 測試視窗同樣要加 `tools/headless.sh` 字首。同一時間只播一部。
4. 播完後，確認輸出有 `license released`。再送出：`herdr agent prompt w1A:p8 "NETFLIX 歸還 <TaskID>，license released"`。lead 把租約改成「無」。
5. 出現 E123 時，持有者停止播放並通知 lead。lead 停止發租約，並通知 coordinator。

目前只有 qa 可以播 Netflix（AGENTS.md）。使用者已同意 qa 播放（2026-12-14，USER-REQUESTS B3）。swe 不申請租約。
