# qa 報告：DSN-PROGRESS-READ

- **Issue：** #440（PR #441）
- **合併 commit：** `3adf6623`（0.8.0）
- **執行檔：** main `53397454` 用 `git archive` 取出後 build，31974048 bytes。`53397454` 包含本任務。
- **日期：** 2026-12-22
- **方式：** REQ-DSN-041 驗收 (1)～(5) 引用單元測試。驗收 (6) 用 Disney+ 租約（19:49～20:05，lead 發）與網頁版（9335）比對。

## 結果：PASS（(1)～(5)）。(6) 未驗證

| 條件 | log 或步驟 | 結果 |
|---|---|---|
| (1) 電影的書籤 | `disney_catalog::tests::details_movie_bookmark`、`bookmark_rules` 都是 ok（`docs/test-reports/.merge-PR-441.log`） | PASS |
| (2) 影集的目前這一集 | `details_show_current_episode` ok | PASS |
| (3) 1 季送 1 次 `userState` | `episodes_user_state` ok | PASS |
| (4) `userState` 失敗 | `episodes_user_state_fails` ok | PASS |
| (5) 繼續觀看 | `continue_watching_bookmarks` ok | PASS |
| 測試總數 | `.merge-PR-441.log`：`1043 passed; 0 failed; 4 ignored`，另一組 `24 passed` | PASS |
| (6) 帳號實測 | 見下方。omniplay 用的設定檔有 PIN，網頁版切不到同一個設定檔 | 未驗證 |

## 驗收 (6) 的經過

- omniplay 用 Disney+ 的第 2 個設定檔（`[disney] profile #2: already current`，共 3 個）。
- 9335 的網頁版原本用另一個設定檔。2 邊首頁有進度的片完全不同：
  - omniplay 首頁 row 1 有 5 張有進度的卡片。
  - 網頁版的「繼續觀看」有 4 部。網頁版首頁的回應中沒有 omniplay 那 5 部。
- qa 在網頁版點第 2 個設定檔。網頁版要求輸入 PIN。qa 照 lead 的指示按「取消」，沒有輸入。
- lead 決定這次不做比對（選 B）。qa 歸還租約，9335 改回 about:blank。沒有播放 Disney+。

設定檔不同時看到的事實（不能當作判定的依據）：

- omniplay 開米奇妙妙屋（`eb0bb177`）的詳細頁：`[disney] userState status=200 pids=26 states=26`。[推論] omniplay 用 `v1.10`，所以 `v1.10` 有 `userState`。log 沒有印版本，沒有確認。
- 同一個詳細頁：`play pick season=1 episode=1 … resume=false`，`progress=-`，集名列 `episode=no`。
- 網頁版（另一個設定檔）的同一部：播放鍵是「繼續」，第 1 季第 1 集 41%（`secondsRemaining` 923）。網頁版的 `POST userState` 送 15 個 pid，HTTP 200。
- 2 邊的設定檔不同，這個差別不判定問題。

## 其他

- 實測中 qa 誤播了 Netflix 1 集（19:50，81642112，11 秒，license 已釋放）。原因是腳本沒有先確認頁面狀態。經過與處理見 lead 的紀錄。之後的 Disney+ 執行都用有檢查的腳本：開到 Netflix 的詳細頁或出現播放就停止。
- 下次實測要先和使用者安排第 2 個設定檔的 PIN（lead 安排）。
