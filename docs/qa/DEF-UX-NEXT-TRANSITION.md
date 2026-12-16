# qa 報告：DEF-UX-NEXT-TRANSITION

- **Issue／PR：** issue #241，PR #245（合併 commit `fcd15ac`）
- **需求：** REQ-UX-035，lead 決定 88
- **版本：** qa 用 `git archive fcd15ac` 自己 build 的 `omniplay`（sha256 開頭 `7948add908d8798e`，和 platform 的 build 相同）。改前的版本是 omniplay-dev `4ec81d7`。
- **日期：** 2026-12-16（21:17～21:50）
- **判定：** PASS（`--fake` 的範圍）

## 測試條件

- 只用 `browse --fake tests/fixtures/browse`。沒有送 Netflix 或 Disney+ 的請求。
- 每次用新的暫時 `HOME` 與 `XDG_*`，設 `OMNIPLAY_NO_AUDIO=1`。開視窗的指令加主 tree 的 `tools/headless.sh`。
- 11 種情況用 swe-130 的 `cases.sh`、`run.sh`、`check.py`（從 platform 的 scratchpad 複製，內容沒有改）。只用按鍵、`tap`、`start-fail`、`start-delay`。
- 截圖用 `magick identify` 量尺寸與平均亮度，再由 qa 看圖確認。

## 結果

| 驗收 | 項目 | 結果 |
|---|---|---|
| 4 | `cargo test --release --locked` | exit 0。lib 587 passed、4 ignored、0 failed（合併前 583）。`omniplay` 執行檔 19 passed |
| 4 | 新增的測試 | `player_next::tests::next_at_the_end`、`browse::tests::next_label_and_season_retry`、`transit_fail_and_back`、`injected_start` 都是 ok |
| 1、3 | 11 種情況 | 11 個都 exit 0 |
| REQ-MSV-061 | 用 REQ-MSV-061 的 2 個搜尋式搜尋 12 個 log | 0 個檔案 |

每次轉場（`check.py` 的輸出）：

| 情況 | 換集 | 記錄的格數，有頁面繪製的格數 | 全螢幕／焦點 開始→結束 | license 順序（released → request） | 開始到新集第 1 格 |
|---|---|---|---|---|---|
| 1 同季，倒數結束 | 89000101 → 89000102 | 12，0 | true/true → true/true | 37.291 → 37.826 | 1.205 s |
| 2 跨季，`N` | 89000104 → 89000201 | 27，0 | true/true → true/true | 18.012 → 19.049 | 1.678 s |
| 3 沒有片尾時間 | 95001000 → 95001001 | 11，0 | true/true → true/true | 28.414 → 28.938 | 1.178 s |
| 4 選集面板選第 3 集 | 89000101 → 89000103 | 18，0 | true/true → true/true | 18.011 → 18.547 | 1.210 s |
| 5a 慢啟播（`start-delay=5`） | 89000101 → 89000102 | 11，0 | true/true → true/true | 18.020 → 23.549 | 6.177 s |
| 5b 慢載入下一季（`--fake-delay-ms 5000`） | 89000104 → 89000201 | 12，0 | true/true → true/true | 45.016 → 50.529 | 6.183 s |
| 6 觀看片尾（`W`） | 沒有換集 | 沒有轉場 | — | — | — |
| 7 啟播失敗後重試 | 89000101 → 89000102 | 26，0 | true/false → true/true（見下方） | 18.013 → 22.512 | 5.137 s |
| 7b 啟播失敗後返回 | — | 6，0 | — | — | `back via=Enter` |
| 8 轉場中按 `Esc` | — | 5，0 | — | — | `back via=Esc` |
| 9 連播確認，第 1～3 次 | 89000101 → 102 → 103 → 104 | 5、4、3，0 | 3 次都是 false/true → false/true | 3 次都是 released 在前 | 1.146、1.115、1.116 s |

- 每次轉場的 `end` 行都是 `details_draws=0 list_draws=0`。license 順序 `check.py` 都判定 OK。
- 5a、5b 扣掉注入的 5 秒後約 1.2 s，在既有的 10 秒上限內。
- 情況 7 的焦點：這次開始時是 `focused=false`。用同一個執行檔再跑情況 7 共 3 次，開始與結束都是 `focused=true`。platform 的那次也是 true。`focused=false` 出現在轉場開始前（無頭顯示上切換全螢幕後的視窗焦點），不是轉場造成的。結束時是 true。

## 畫面

| 截圖 | 改前（`4ec81d7`，情況 2） | 改後 |
|---|---|---|
| 換集中 | 1280×720 詳細頁，選集清單上疊「準備播放… Esc：取消」 | 1920×1080 黑底，「接力測試影集　第 2 季第 1 集」與「準備播放下一集…　Esc：取消」 |
| 啟播失敗（情況 7） | — | 1920×1080 黑底，集名、「無法播放：測試注入的啟動失敗。」、「重試」「返回」按鈕、按鍵說明 |
| 返回（7b、8） | — | 1280×720 詳細頁 |

- 改後轉場期間的 59 張截圖都是 1920×1080，平均亮度 0.251～0.261（含 alpha 的平均。黑底 RGB 是 0，alpha 是 1）。改前的 3 張是 1280×720，平均 0.358～0.360。

## 沒有驗證的項目

- Netflix 真實影集的連續 2 集與跨季：等使用者試看結束後，qa 實測（lead 在 issue 的留言）。
- X11 換集後離開全螢幕時的視窗位置還原（PR 的已知限制）：qa 的無頭顯示是 Wayland（KWin），不能測。
- `docs/usage.md` 第 477、478 行和新行為不同（PR 的已知限制），要另派文件修改。
- clippy、regress：qa 沒有重跑，以 platform 的結果為準（`docs/test-reports/DEF-UX-NEXT-TRANSITION.md`）。
