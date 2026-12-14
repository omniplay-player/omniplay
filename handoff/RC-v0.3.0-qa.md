# qa → lead：v0.3.0-rc.1 的 Netflix 項目，申請 RC-v0.3.0 租約

- 執行檔：`~/.local/bin/nfview-rc` 與 `~/.local/bin/nfplay-rc`（v0.3.0-rc.1，`fff5da5`）。片名用 81205851。
- 每一項都經 `tools/nflease.py run --` 與主 tree 的 `tools/headless.sh`，間隔 ≥ 300 秒。
- 步驟和 main 上做過的相同（`handoff/G7-PLAY-qa.md`「13:2x 追加項目的步驟」與「B3-PLAY」），只換成 rc 的執行檔。nfview 的播放只送 1 次 SIGINT（決定 49）。cc2、bc 是缺陷本身要測的 2 次 SIGINT，和 main 時相同。

| 次 | 驗收項目 | 動作 | license |
|---|---|---|---|
| nfb | B1、DEF-CATALOG-SITE、DEF-SEARCH、B2、B3 | `catalog home`、`continue`、`details`、`seasons`、`episodes`、`search`（6 個字詞），再瀏覽 2 次。不播放。不做 B1 Q13（要等 15 分鐘，main 已測） | 0 |
| b3a | B3-PLAY A（REQ-BRW-022） | 瀏覽 →「繼續觀看」第 1 部 → 播放，Esc 回詳細頁，Enter 再播，q 結束 | 2 |
| b3b | B3-PLAY B | Enter 後 0.3 s Esc 取消，再 Enter 播放，15 s 後送 1 次 SIGINT | 1 |
| b4a | B4-WIRE（REQ-BRW-051、052） | `NFVIEW_INJECT_NET_ERR=60:30:msl`，跳轉、暫停、繼續、結束 | 1 |
| b4b | B4-WIRE（REQ-BRW-023） | 瀏覽，開 81205851（用 nfb 的 `home1.txt` 找排與欄），看 `start_s` | 1 |
| b4c | B4-FIX（片尾後重播） | `seek=4415`，播完後按播放鍵，暫停、跳轉、結束 | 1 |
| cc2 | DEF-NFVIEW-CTRLC2 | 播放 15 s 後送 2 次 SIGINT（間隔 10 ms），不送第 3 次 | 1 |
| bc | DEF-BROWSE-CTRLC | 瀏覽中按 Enter，「準備播放」時送 2 次 SIGINT | 0～1 |
| bt | DEF-BRAND-TEXT | `NFVIEW_INJECT_NET_ERR=0:60:msl`，第 20 秒 q | 0 |
| rc11 | DEF-RC2-SIGINT（nfplay-rc） | 確認 mpv IPC 可連後送第 1 次 SIGINT，mpv 結束後送第 2 次 | 1 |

- 合計最多 9 次 license、10 次 run。每次間隔 300 秒，加播放時間，約 65 分鐘。申請 90 分鐘。
- 沒有第 7 次（release 失敗）。每一項都要有 `license released`。
- 停止條件：
  - 出現 E123、`LEASE WARN` 或 `license release failed`。
  - 有 `license ok` 卻沒有 `license released`。
  - catalog 請求連續失敗 3 次。
  - 這時停止播放，return 租約，通知 lead。
- 到期前 13 分鐘還沒開始的項目不播。做完立刻 return。
- b4b 在 main 時腳本的路徑錯誤，沒有開到 81205851。這次用同一張租約 nfb 產生的 `home1.txt`，找不到 81205851 時用「繼續觀看」排第 1 欄，並在報告中寫明。
- 不在申請內：
  - G7-RETRY、DEF-E123-MSG 的真實 E123：要使用者在其他裝置占住名額。改用 `NFVIEW_FAKE_E123` 在本機測。
  - DEF-SUB-BG 的截圖拒絕：pm 已從 0.3.0 rc 套件移除。
- 不用 Netflix 的部分（假資料、Sintel、回歸、低負載量測）現在開始，用 rc 的執行檔。

## 22:48 租約誤歸還（qa 的腳本錯誤），申請重新 grant

- 22:48:27 腳本啟動後，立刻判定「到期前 13 分鐘」已過，return 了 `RC-v0.3.0`。沒有執行任何 run，沒有 license。
- 原因：截止時間寫成 `00:04`，`date` 解讀成今天的 00:04（已經過去）。已改成 `2026-12-15T00:04`，並確認解讀正確。
- 請 lead 重新 grant `RC-v0.3.0`（90 分鐘）。內容與順序照上方的表，不變。截止時間改成新租約到期前 13 分鐘。

## 結果（23:46）：10 次 run 都完成，租約已 return

- 執行檔：`nfview-rc`、`nfplay-rc` 都是 `/home/foxdie/.local/opt/nfplay/v0.3.0-rc.1/`。片名 81205851（b3b 是 20557937，b4b、bc 開「繼續觀看」第 1 部 81205849 的 81205851）。
- 22:49:07～23:45:47。license 9 次，都有 `license released`。沒有 E123、`LEASE WARN`、`license release failed`。
- 23:45:47 return（`returned RC-v0.3.0`，`holder: none`）。

| 次 | 開始 | 結果 |
|---|---|---|
| nfb | 22:49:07 | catalog 27 次都結束碼 0，`http_err=0`。搜尋 7 個字詞各 47 筆（結果不同），`zzqqxx123` 是 `no results`。瀏覽 2 次結束碼 0，中文搜尋 `count=47`。海報 40 次，失敗 0 |
| b3a | 22:57:41 | 2 次播放，Esc 與 q 各 1 次，每次 `license released`，回到詳細頁 |
| b3b | 23:04:59 | Esc 取消（`play cancel`，沒有 license），再播放，SIGINT 後 `via=Ctrl-C license released`，結束碼 130 |
| b4a | 23:10:40 | 注入期間 `keepAlive` 與 `engage` 回報失敗，播放不中斷。之後回報成功，`stop position=699 ok` |
| b4b | 23:17:32 | `start_s=699 (bookmark)`，和 b4a 最後的回報位置 699 相同 |
| b4c | 23:23:15 | 片尾後按播放，`replay from 0`，新的 `start position=0 ok`。之後暫停、跳轉、結束都有回報。`license ok` 1 次 |
| bc | 23:29:28 | 2 次 SIGINT 時 license 請求還在進行：`waiting for the license request to finish`、`finishing license release`、`license released`，結束碼 130 |
| bt | 23:34:49 | `Error: 無法建立播放連線。請檢查網路後重新播放。`，含中文又含服務名稱的行 0 行，`license ok` 0 次 |
| cc2 | 23:39:59 | 2 次 SIGINT（間隔 10 ms）：提示 2 行，`license released`，結束碼 130 |
| rc11 | 23:45:26 | 第 1 次 SIGINT 23:45:46.664（pid 47271），mpv 23:45:46.700 結束，第 2 次 23:45:46.703。`finishing license release`、`license released`，結束碼 0 |

- 每次的 log 都沒有 cookie、token 與帶 query 的網址。
- b4b：`home1.txt` 沒有 81205851，照計畫開「繼續觀看」第 1 部。
- b3a 的 CPU 30.6%、PSS 333 MiB 只記錄（load 5.47，沒有經 lowload）。

## 00:4x qa 報告完成（v0.3.0-rc.1，32 個任務）

- 32 份 `docs/qa/<ID>.md` 都有 `**版本：** v0.3.0-rc.1`（commit `f95ae0c` 與前一筆）。
- `tools/release.py promote 0.3.0 --check`：qa 報告都通過。剩下的 WAIT 是 pm 的項目：B1、B3、B3-PLAY、B4-WIRE、DEF-CATALOG-SITE、B4-FIX 的 backlog 是 `Merged`，`docs/changelog.md` 沒有 `## v0.3.0`。
- 要 pm 判定的項目：
  - B3-PLAY 條件 7（REQ-BRW-062）：CPU 27.1% PASS。PSS 327 MiB 超過 300 MiB。單獨 `test-play` 也是 325～326 MiB。組成見 TD-PSS-BUDGET。
  - B1：Q2、Q10、REQ-BRW-002、003 要和網頁版對照，qa 沒有網頁版，只記錄。Q13 沒有重測（main 已測）。
  - G7-RETRY、DEF-E123-MSG：只用 `NFVIEW_FAKE_E123` 測。真實 E123 要使用者占住名額。
  - DEF-SUB-BG 的 CPU 與 TD-PSS-BUDGET 的 PSS 量測是 `lowload=0`，只記錄。判定項目不受影響。
