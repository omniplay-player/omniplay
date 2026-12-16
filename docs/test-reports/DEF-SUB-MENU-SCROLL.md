# 測試報告：DEF-SUB-MENU-SCROLL

- **Issue／PR：** issue #236，PR #240（head `8190b53`）
- **Review：** PASS（issue #236 lead 留言）
- **合併 commit：** `6bab125`（`tools/issue.py merge 240`）
- **版號線：** v0.4.0
- **日期：** 2026-12-16

## 改動檔案（PR）

- `src/player_menu.rs`（+187 −9）：字幕欄的清單有高度上限，超過時可以捲動。焦點項目一定在可見範圍內。「關閉」固定在欄標題下方，不跟著捲動（lead 的派工決定）。
- `src/ui.rs`（+34）：`NFVIEW_UI_SCRIPT` 加 `wheel=<x>,<y>,<dy>`。
- `tests/fixtures/subs-40/`：40 個 1 行的 vtt。

## 檢查程序

1. 合併前確認 PR head 是 `8190b53`。
2. 合併經 `tools/lowload.sh --max 99 --hold 1` 取得 `nfperf.lock` 後執行（等待 1 s），再執行 `tools/issue.py merge 240`。
3. review 指出 PR 的 regress 用 clippy 修正前的 build。這裡全部用 platform-merge 的 `omniplay` 重跑（`797400d`，和 `6bab125` 只差 `docs`、`tasks`、`handoff`）。base 是 DEF-DSN-SHOWKIND 合併後的 `omniplay`（`4ec81d7`）。
4. 開視窗的指令加主 tree 的 `tools/headless.sh`。每次用新的暫時 `HOME`、`XDG_*`，設定 `OMNIPLAY_NO_AUDIO=1` 與 `NFVIEW_UI_LAYOUT=1`。只用 Sintel 與本機字幕檔，沒有送 Netflix 或 Disney+ 的請求。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 576 passed，4 ignored，0 failed（合併前 572）。`omniplay` 執行檔 19 passed（和合併前相同） |
| 驗收 2 | 同上 | `player_menu::tests::list_height_limit`、`focus_in_view`、`scroll_only_when_needed`、`new_menu_scrolls_to_its_item`，`ui::tests::script_points` 都是 ok |
| clippy | `cargo clippy --release --locked --all-targets -- -D warnings`（platform-merge） | exit 0 |
| 合併與 push | `tools/issue.py merge 240` | `MERGED PR #240 (DEF-SUB-MENU-SCROLL) as 6bab125; pushed main` |
| 驗收 1 按鍵 | `test-play 32`，Sintel 加 40 個 `--subs`（字幕欄 51 項）。`sub=off`，`key=a`，`arrowdown` 55 次，`enter` | exit 0。`subtitles=zh-Hant via=menu-key`（最後 1 個） |
| 驗收 1 關閉 | 再 `key=a`，`arrowup` 55 次，`enter` | `subtitles=關閉 via=menu-key` |
| 驗收 1 截圖 | `open-720.png`、`last-720.png`、`reopen-720.png`、`top-720.png` | 1280x720。面板在畫面內，頂端 y=16，「關閉」在欄標題下方。`last-720.png` 的 `zh-Hant` 反白在清單底端 |
| 驗收 1 滾輪 | `wheel=1080,400,-3000`（1280x720）、`F` 後 `wheel=1700,500,-3000`（1920x1080） | `wheel-720.png`、`wheel-fs.png`：清單捲到底，`zh-Hant` 完整可見，右邊有捲動條，「關閉」仍在上方 |
| 驗收 3 | Sintel 的 10 個字幕，`sub=off`、暫停、`key=a` 截圖，`key=right` 截圖，base 與新版 | `compare -metric AE`：`few.png` 0，`few2.png` 0 |
| regress | `tools/regress.sh --base <DEF-DSN-SHOWKIND 的結果>` | `summary pass=16 diff=0`，exit 0 |

- 第 1 次執行驗收 1 時，`arrowdown` 50 次從 3.1 s 開始，第 1 張截圖在 3.0～3.38 s。結果停在 `vi`（倒數第 3 個），少了 2 次按鍵。截圖期間送出的按鍵沒有生效，這是腳本時間的問題。第 2 次把截圖移到 2.5 s，按鍵從 3.5 s 開始，改成 55 次（多按的停在最後 1 項），結果是 `zh-Hant`。
- 驗收 3 的腳本暫停後沒有結束程式，2 個都在 120 秒後由 `timeout` 結束（exit 124）。截圖在這之前已存檔。
- `load_max` 是 20.65（合併）與 27.61（regress），本機有不屬於本專案的負載。結果都通過門檻，依決定 79 採用。

## 沒有驗證的項目

- 網頁版的「關閉」是否跟著捲動：lead 列進 UX-OBS-1 的觀察項目。不同時另開缺陷。
- Netflix 與 Disney+ 真實的多字幕片：由 qa 實測。

## 交給 qa

- 照 issue #236 的驗收條件。
- 字幕很多的片子：開「音軌與字幕」，用方向鍵與滾輪捲到最後 1 項，確認「關閉」一直看得到。
