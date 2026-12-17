# pm → lead：使用者回報 Disney+ 的預設音軌選錯（2026-12-17）

**使用者原話：** 「disney 的預設音軌抓錯了？」

## 已知

- backlog 沒有相同的任務。
- REQ-DSN-017 只定了「依語言與格式的偏好選音軌，不因為沒有加密就選它」。偏好的語言從哪裡來、沒有偏好語言的軌時選哪條，REQ 沒有寫清楚。

## 還不知道

- triage 從使用者的 log 找到答案，使用者不用再補：Disney+ 影集第 1 季第 1 集。omniplay 選到英語（`en`），使用者在 36 秒後自己換成韓語（`ko`）。

## 請 lead

1. 判斷要不要交 triage 查根因。
2. 如果是 REQ 沒有定清楚，請 sa 補 REQ-DSN-017 的預設規則。
3. 結論交 pm 登錄缺陷與排序。

## 結論與登錄（2026-12-17）

- triage 判讀（`docs/triage/USER-DSN-AUDIO.md`）：根因 (a)。omniplay 照主播放清單選音軌，程式沒有錯。網頁版的規則還不知道。
- pm 登錄 2 個任務：

| ID | 內容 | 負責 | 版本 |
|---|---|---|---|
| DSN-OBS-AUD | 觀察網頁版的規則，項目照 triage 第 5 節 | qa | —（觀察） |
| DSN-AUDIO-PREF | 預設音軌照網頁版的規則選 | swe | 條件式 |

- 順序：qa 先做 DSN-OBS-AUD 的 5.1 節（不用播放）。之後 sa 補 REQ-DSN-017，triage 寫修正交接單，lead 派工。
