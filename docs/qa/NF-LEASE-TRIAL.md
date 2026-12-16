# qa 報告：NF-LEASE-TRIAL

- **Issue／PR：** issue #214，PR #215（合併 commit `c92d3c3`）
- **版本：** `c92d3c3` 的 `tools/`，用 `git archive` 取出。主 tree 的 `tools/nflease.py`、`tools/test_nflease.py`、`tools/patrol.py`、`tools/hooks/display_guard.py` 和 `c92d3c3` 相同。只改工具，qa 沒有 build。不是 rc。
- **日期：** 2026-12-16
- **執行環境：** Python 3.14.10，`python3 -I -B`。所有案例都用暫存的 `NF_LEASE_DIR` 與假 herdr（`HERDR_BIN_PATH`）。qa 沒有發真的租約，沒有播放，沒有送真的通知。正式租約只用 `status` 讀 1 次。
- **結論：** PASS（issue #214 的驗收，模擬範圍）。

## 結果

| 驗收 | 結果 | 證據 |
|---|---|---|
| 單元測試 | PASS | 主 tree：`test_nflease.py` `Ran 26 tests`，`OK`。`test_patrol.py` `Ran 22 tests`，`OK`。`test_display_guard.py` `Ran 31 tests`，`OK` |
| 預設單路，只有 lead 能啟用 | PASS | qa 案例 a、b、c：空的狀態只有原來的 2 行。qa 執行 `trial on` 被拒（`only lead (w1A:pAT) ...`）。沒有啟用時 lead 的 `grant --slot trial` 被拒（`Netflix trial is off`） |
| 原路是 USER-BROWSE 時才發第 2 路，持有者是 qa | PASS | 案例 d、e：原路發給 USER-BROWSE 後，`trial on`，`grant QA-T qa --slot trial` 發給 `w1A:p8`，期限 30 分鐘 |
| 合計最多 2 路，不產生第 3 路 | PASS | 案例 g：原路再 `grant` 被拒。案例 h：第 2 路再 `grant` 被拒（`at most 2 Netflix leases`） |
| Disney+ 不變 | PASS | 案例 f：`--service disney --slot trial` 被拒（`--slot trial is only for Netflix`） |
| 錯誤的 pane 被拒 | PASS | 案例 i：其他 pane 執行 `run --slot trial` 被拒，不執行指令 |
| `return` 不跨槽 | PASS | 案例 j：qa 不加 `--slot` 的 `return` 被拒，第 2 路的持有者保留。案例 k：`return --slot trial` 只清第 2 路 |
| 第 2 路的檔案自己一套 | PASS | 暫存目錄有 `lease-trial.json`、`lease-trial.lock`、`state-trial.lock`、`trial.json`、`account.lock`，原路照舊用 `lease.json` |
| 通知送到正確的 pane | PASS | 假 herdr 收到 3 則：USER-BROWSE 核准給 coordinator `w1A:p2`、試用核准給 qa `w1A:p8`、試用歸還給 lead `w1A:pAT`。pane 來自 `roles.json` |
| 舊版程序占鎖、輸出和改前相同、異常結束、PID 重用、E123、未釋放、30 秒上限 | PASS | 單元測試的案例 (2)～(11) 與 `Compat`，在主 tree 執行時都通過 |
| 試用預設關閉，正式租約沒有改變 | PASS | 正式狀態目錄沒有 `trial` 開頭的檔案。執行前後檔案清單相同，`*.json` 的 md5 相同。`status`：原路仍是 USER-BROWSE（`w1A:pAJ`，PID 34592，`EXPIRED` 但仍在播放），沒有 `trial` 行。Disney+ 的持有者不變 |

## 第 1 次實播（第 2 路，2026-12-16）

- **依據：** lead 決定 90、決定 93 第 4 項。lead 18:10:50 發第 2 路租約（`NF-LEASE-TRIAL`，`w1A:p8`，到 18:40）。
- **主租約：** 使用者的 `USER-DSN`（`w1A:pBD`）持有。這次播放前後，主租約的持有者與到期時間都沒有改變。
- **工具：** 主 tree `1edd600` 的 `tools/nflease.py`（LEASE-2WAY 合併後）。
- **執行檔：** `~/.local/opt/omniplay-dev/c77e354/omniplay`（sha256 開頭 `8c62d13dc6a7abf8`）。`c77e354` 到 `1edd600` 只改選片畫面的檔案（M6），播放的程式碼相同。主 tree 沒有 build 好的執行檔，租約只有 30 分鐘，所以沒有重新 build。
- **指令：** `tools/nflease.py run --slot trial -- tools/headless.sh <執行檔> play 81205851`，只播 1 次。

| 項目 | 結果 |
|---|---|
| 播放時間 | 18:11:12～18:11:43（31 秒）。第 1 個畫面在 0.888 秒。工具在 30 秒時送 SIGINT，exit 130 |
| 畫面 | `frames: shown=534 dropped=0 (0.00%) span=22.77s avg_fps=23.40` |
| license | `license ok: 2 usable key(s)`。結束時 `license released` 1 次（`release_ms=192`） |
| E123 | 0 次 |
| 歸還 | `returned NF-LEASE-TRIAL (trial)`。`status` 顯示第 2 路沒有持有者，`trial last playback ended 18:11:43` |
| 殘留程序 | 歸還後 `pgrep -fa 'omniplay play'` 沒有播放程序 |
| log 搜尋 | `rg 'eyJ\|Bearer\|hmac=\|NetflixId\|@'` 0 筆 |
| 使用者的播放 | 沒有受影響。依 lead 讀使用者 log 的結果（見下面）。qa 沒有讀使用者的 log |

依 lead 讀使用者 log 的結果（`w1A:pBD`，lead 只看播放的狀態行）：

- 使用者當時在播 Netflix（主租約 `USER-DSN`），程序仍在執行。
- 第 2 路播放的時間，對應使用者 log 的 `sync t=495`～`525` 左右。lead 由 `epoch` 換算，誤差約數秒。
- 這段時間的 `sync pts-clock` 在 -0.5～-1.4 ms，和前後相同。
- 跨過這段時間的 2 次 `keepAlive`（position 756、816）都成功。
- 沒有 E123、錯誤或停止的行。
- 有 2 次 rebuffering（11 ms、30 ms），約在 18:10:33，比第 2 路開始早約 40 秒，和第 2 路無關。

## 說明

- 在 `git archive` 取出的目錄執行 `test_nflease.py` 時，有 2 個測試跳過：`Compat.test_same_as_before` 與案例 (2)。這 2 個測試用 `git show` 取舊版，沒有 `.git` 就跳過。改在主 tree 執行（檔案和 `c92d3c3` 相同）時，26 個全部執行並通過。
- `roles.json` 在 `c92d3c3` 已是 `lead=w1A:pAT`、`qa=w1A:p8`。

## 沒有驗證的項目

- 真的第 2 路試播：2026-12-16 18:11 做了 1 次，結果見「第 1 次實播」。使用者的播放沒有受影響（lead 確認）。
- 共用登入、MSL、儲存、進度寫入的衝突：只有實播才能確認。以 PR #215 的說明為準。

## 原始資料

- scratchpad 的 `lt.sh`（qa 案例）與 `lt/`（暫存狀態、假 herdr 的紀錄）。
