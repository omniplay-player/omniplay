# qa 報告：DEF-SUB-MENU-SCROLL

- **Issue／PR：** issue #236，PR #240（合併 commit `6bab125`）
- **版本：** qa 用 `git archive 6bab125` 自己 build 的 `omniplay`（sha256 開頭 `0ea4f65097985f84`）。驗收 3 的 base 是 omniplay-dev `4ec81d7`。
- **日期：** 2026-12-16（19:45～20:11）
- **判定：** PASS（公開內容的範圍）

## 測試條件

- Sintel 加 `tests/fixtures/subs-40/` 的 40 個本機字幕（`test-play 36`，每個檔案 1 個 `--subs`）。字幕欄共 51 項：關閉、Sintel 的 10 個、本機的 40 個。
- 每次用新的暫時 `HOME` 與 `XDG_*`，設 `OMNIPLAY_NO_AUDIO=1` 與 `NFVIEW_UI_LAYOUT=1`。開視窗的指令都加主 tree 的 `tools/headless.sh`。
- 操作只用 `NFVIEW_UI_SCRIPT`。方向鍵每 0.12 秒按 1 次，截圖不和按鍵重疊。沒有送 Netflix 或 Disney+ 的請求。

## 結果

| 驗收 | 操作 | 結果 |
|---|---|---|
| 4：`cargo test` | `cargo test --release --locked` | exit 0。lib 576 passed、4 ignored、0 failed（合併前 572）。`omniplay` 執行檔 19 passed |
| 2：計算 | 同上 | `player_menu::tests::list_height_limit`、`focus_in_view`、`scroll_only_when_needed`、`new_menu_scrolls_to_its_item`、`ui::tests::script_points` 都是 ok |
| 1：按鍵選最後 1 個 | `sub=off`，`key=a`，下方向鍵 55 次，`Enter` | `subtitles=zh-Hant via=menu-key`（最後 1 項） |
| 1：按鍵選「關閉」 | 再 `key=a`，上方向鍵 55 次，`Enter` | `subtitles=關閉 via=menu-key` |
| 1：1280x720 截圖 | `last-720.png` | 面板在畫面內。「關閉」在「字幕」標題下方。清單捲到底，`zh-Hant` 反白在清單底端 |
| 1：滾輪 | `wheel=1080,400,-3000`（1280x720），`F` 後 `wheel=1700,500,-3000`（1920x1080） | `wheel-fs.png`：清單捲到底，`zh-Hant` 完整可見，右邊有捲動條。「關閉」仍在標題下方，不跟著捲動 |
| 3：項目少時和 main 相同 | Sintel 的 10 個字幕，`sub=off`、暫停、`key=a` 截圖，`key=right` 截圖，base 與新版 | `compare -metric AE` 2 張都是 0.0647（1280x720 中只有 1x3 像素，最大差 3%）。位置在左下的進度條起點，不在選單。原因是暫停的時間點有微小差異。選單部分相同 |
| REQ-MSV-061 | 用 REQ-MSV-061 的 2 個搜尋式搜尋所有 log | 0 個檔案 |

## 說明

- 全螢幕的截圖中 `ms` 有反白。這是滑鼠停在清單上（滾輪的位置）造成的 hover，不是焦點。
- platform 驗收 3 的 AE 是 0，qa 是 0.0647。差異在進度條，和本任務的選單無關。

## 沒有驗證的項目

- Netflix 與 Disney+ 真實的多字幕片：要帳號。可以的話在 DSN-ACCT-1 的播放中開選單確認，結果補進本報告。
- 網頁版的「關閉」是否跟著捲動：UX-OBS-1 的 E 項。
- clippy、regress：qa 沒有重跑，以 platform 的結果為準（`docs/test-reports/DEF-SUB-MENU-SCROLL.md`）。
