# qa 報告：DEF-BRW-HWHEEL

- **Issue／PR：** issue #238，PR #239（合併 commit `ea4afa2`）
- **版本：** qa 用 `git archive ea4afa2` 自己 build 的 `omniplay`（sha256 開頭 `8bb9fbdbfa977ce3`）。base 是 omniplay-dev `4ec81d7`。`4ec81d7` 到 `ea4afa2` 只多 DEF-SUB-MENU-SCROLL（播放器選單）與本任務，選片畫面只有本任務的改動。
- **日期：** 2026-12-16（20:10～20:29）
- **判定：** PASS（`cargo test` 與 `--fake` 的範圍）

## 測試條件

- 只用 `--fake tests/fixtures/browse`（取自 `ea4afa2`）。沒有送 Netflix 或 Disney+ 的請求。
- 每次用新的暫時 `HOME` 與 `XDG_*`，設 `OMNIPLAY_NO_AUDIO=1`。開視窗的指令都加主 tree 的 `tools/headless.sh`。
- `NFVIEW_UI_SCRIPT` 的 `wheel=` 在選片畫面只送直向、`Line` 單位的整數格，不能送橫向或 `Point` 單位的事件。驗收 2 照 issue 的「不能時」只用 `cargo test`。

## 結果

| 驗收 | 操作 | 結果 |
|---|---|---|
| 3：`cargo test` | `cargo test --release --locked` | exit 0。lib 582 passed、4 ignored、0 failed（合併前 576）。`omniplay` 執行檔 19 passed |
| 1：滾輪的計算 | 同上 | `smooth_horizontal_wheel_adds_up`、`shift_smooth_vertical_wheel_moves_in_row`、`horizontal_wheel_direction_change_resets`、`line_wheel_unchanged`、`horizontal_wheel_rest_reset_on_row_change`、`horizontal_wheel_rest_reset_after_details` 都是 ok |
| 1：`Line` 單位不變 | 直向滾輪往下 1 格、往下 2 格、往上 1 格，右、右、左方向鍵，再往下 1 格，base 與新版 | 2 版的焦點都是 `row=0 col=0` → `row=1` → `row=3` → `row=2` → `col=1` → `col=2` → `col=1` → `row=3 col=0`。2 版都 exit 0，88 行。去掉數字後 log 0 行差異 |
| 截圖 | 5 個時間點，`compare -metric AE` | 5 張都是 0 |
| REQ-MSV-061 | 用 REQ-MSV-061 的 2 個搜尋式搜尋 2 個 log | 0 個檔案 |

## 沒有驗證的項目

- 驗收 2：腳本不能送橫向與 `Point` 單位的事件，只用 `cargo test`。
- 真實的觸控板與橫向滾輪：測試視窗不可以開在使用者的桌面，qa 不能操作實機。交使用者用 rc 確認：觸控板橫向滑 1 次，焦點只移 1 張，不跳過多張。
- clippy、regress：qa 沒有重跑，以 platform 的結果為準（`docs/test-reports/DEF-BRW-HWHEEL.md`）。

## v0.4.0-rc.1 重測

- **版本：** v0.4.0-rc.1（`526e24b`）
- **執行檔：** `~/.local/bin/omniplay-rc`（`/home/foxdie/.local/opt/omniplay/v0.4.0-rc.1/omniplay`，sha256 開頭 `7948add908d8798e`）
- **判定：** PASS（不用帳號的範圍）
- **日期：** 2026-12-17 00:34
- **執行環境：** 只用 `--fake`（`526e24b` 的 `tests/fixtures/browse`）。新的暫時 `HOME` 與 `XDG_*`，設定檔預先選好假資料的第 1 個設定檔。設 `OMNIPLAY_NO_AUDIO=1`。開視窗的指令加主 tree 的 `tools/headless.sh`。load 約 34。

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| 3：`cargo test` | — | rc 的 `cargo test --release --locked`（platform，`docs/releases/v0.4.0-rc.1.log`，`526e24b`）：lib 587 passed，0 failed，4 ignored。omniplay bin 19 passed。rc 沒有跑 clippy，clippy 以合併時 platform 的結果為準 |
| 1：滾輪的計算 | — | 單元測試，見 rc 的 `cargo test --release --locked`（platform，`docs/releases/v0.4.0-rc.1.log`，`526e24b`）：lib 587 passed，0 failed，4 ignored。omniplay bin 19 passed。rc 沒有跑 clippy，clippy 以合併時 platform 的結果為準 |
| 1：`Line` 單位不變 | PASS | 直向滾輪往下 1 格、往下 2 格、往上 1 格，右、右、左方向鍵，再往下 1 格。焦點：`row=0 col=0` → `row=1` → `row=3`（經 `row=2`）→ `row=2` → `col=1` → `col=2` → `col=1` → `row=3 col=0`。和 main 驗收時 base 與新版的順序相同。exit 0，88 行（main 驗收也是 88 行） |
| 截圖 | PASS | 5 個時間點的截圖都有存檔。這次只有 rc，沒有 base 的逐像素比較 |
| REQ-MSV-061 | PASS | 2 個搜尋式搜尋 1 個 log，0 個檔案 |

### 沒有重測的項目

- 驗收 2（橫向與 `Point` 單位）：腳本不能送這種事件，只靠 `cargo test`。和 main 驗收相同。
- 真實的觸控板與橫向滾輪：測試視窗不可以開在使用者的桌面。交使用者用 rc 確認。
- clippy、regress：qa-2 的 rc regress：`summary pass=16 diff=0`，`load_max=35.45 lowload=1`（`--max 99 --hold 1`，`--base` 是 platform 的 m187 結果）

### 原始資料

- qa-2 scratchpad 的 `D2/misc.sh`、`D2/misc.txt`、`D2/hw/`。
