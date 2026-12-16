# 測試報告：DEF-BRW-HWHEEL

- **Issue／PR：** issue #238，PR #239（head `878564c`）
- **Review：** 第 2 輪 PASS（issue #238 lead 留言）
- **合併 commit：** `ea4afa2`（`tools/issue.py merge 239`）
- **版號線：** v0.4.0
- **日期：** 2026-12-16

## 改動檔案（PR）

- `src/browse.rs`（+133 −1）：選片畫面的橫向滾輪與 `Point` 單位（觸控板）的事件累加到 1 格才移動焦點。Shift 加直向事件當成橫向。方向改變、換排、開詳細頁時重新累加。`Line` 單位的行為不變。

## 檢查程序

1. 合併前確認 PR head 是 `878564c`。
2. 合併經 `tools/lowload.sh --max 99 --hold 1` 取得 `nfperf.lock` 後執行（等待 1 s），再執行 `tools/issue.py merge 239`。
3. base 是 DEF-SUB-MENU-SCROLL 合併後的 `omniplay`（`6bab125`）。新版是 platform-merge 的 `omniplay`（`78b5da8`，和 `ea4afa2` 只差 `docs`、`tasks`、`handoff`）。
4. 開視窗的指令加主 tree 的 `tools/headless.sh`。每次用新的暫時 `HOME`、`XDG_*`，設定 `OMNIPLAY_NO_AUDIO=1`。只用 `--fake` 與公開測試內容，沒有送 Netflix 或 Disney+ 的請求。
5. 比對 log 前，去掉時間欄位、播放秒數與暫時路徑，再排序。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 582 passed，4 ignored，0 failed（合併前 576）。`omniplay` 執行檔 19 passed（和合併前相同） |
| 驗收 1 | 同上 | `smooth_horizontal_wheel_adds_up`、`shift_smooth_vertical_wheel_moves_in_row`、`horizontal_wheel_direction_change_resets`、`line_wheel_unchanged`、`horizontal_wheel_rest_reset_on_row_change`、`horizontal_wheel_rest_reset_after_details` 都是 ok |
| clippy | `cargo clippy --release --locked --all-targets -- -D warnings`（platform-merge） | exit 0 |
| 合併與 push | `tools/issue.py merge 239` | `MERGED PR #239 (DEF-BRW-HWHEEL) as ea4afa2; pushed main` |
| 一行試播 | `NFVIEW_UI_SCRIPT='3:wheel=-1;4:key=Right;5:key=Q'`（加 2 張截圖），base 與新版 | 2 個都 exit 0，63 行。焦點 `row=0 col=0` → `row=1 col=0` → `row=1 col=1`。log 去掉時間後 0 行差異。截圖 `compare -metric AE` 都是 0 |
| 播放不變 | 選片畫面選片播放、Esc，base 與新版 | 2 個都 exit 0，185 行。`license released` 都是 1 次。差異只有 1 行：海報載入數 `loading=20` 對 `loading=19`（海報載入的時間不同） |
| 敏感字串 | `rg 'hmac=\|psid=\|aid=\|did=\|eyJ\|Bearer'`（4 個 log） | 0 筆 |
| regress | `tools/regress.sh --base <DEF-SUB-MENU-SCROLL 的結果>` | `summary pass=16 diff=0`，exit 0 |

- `load_max` 是 21.52（合併）與 13.66（regress），本機有不屬於本專案的負載。結果都通過門檻，依決定 79 採用。

## 沒有驗證的項目

- 驗收 2：選片畫面的 `wheel=<n>` 只能送直向、整數格的步數，不能送橫向或 `Point` 單位的事件。PR 依「不能時」的分支只用 `cargo test`。這裡也沒有實機的觸控板測試。
- 真實觸控板與橫向滾輪：由 qa 或使用者在桌面確認。

## 交給 qa

- 照 issue #238 的驗收條件。
- 觸控板橫向滑動 1 次，焦點應只移 1 張，不跳過多張。
