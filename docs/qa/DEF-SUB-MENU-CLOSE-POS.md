# qa 報告：DEF-SUB-MENU-CLOSE-POS

- **Issue：** #269
- **說明：** 合併時沒有 qa 報告。本檔從 v0.5.0-rc.1 的 rc 重測開始。

## v0.5.0-rc.1 重測

- **版本：** v0.5.0-rc.1（`0121c5a4`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `af6eb69ae0a11b30`）
- **判定：** PASS（假資料的範圍。服務的字幕清單是帳號實測，qa 另做）
- **日期：** 2026-12-17 23:48～23:52
- **執行環境：** 暫時的 HOME 與 XDG_*，主 tree 的 tools/headless.sh，`OMNIPLAY_NO_AUDIO=1`。`NFVIEW_UI_LAYOUT=1`。`test-play 58`（Sintel 的 10 個字幕，加 rc commit 的 `tests/fixtures/subs-40/` 40 個，每個 vtt 1 個 `--subs`）。load（1 分鐘值）5.40～5.00。
- **方法：** 照 PR #272 驗收 1、2 的步驟，1280x720 與全螢幕 1920x1080 各 1 組。方向鍵每 0.12 秒 1 次：`sub=off`，`key=a`，`arrowdown` 50 次，`enter`。`key=a`，`arrowup` 55 次，`enter`。`key=a`，`wheel`。之後 `key=escape`，`key=f`，在全螢幕重做。

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| 開面板 | PASS | `t=2.000 menu panel open focus=Subs ... subs: 關閉 nl en fr de it ...`。截圖：「關閉」是清單第 1 項，打勾並反白，在「字幕」標題下方 |
| 往下到最後 1 個字幕（720） | PASS | 截圖：清單捲到底，`zh-Hant` 反白，「關閉」不在畫面內，標題下方第 1 列是 `ms`。`t=11.501 subtitles=zh-Hant via=menu-key` |
| 重開面板捲到選中的項目（720） | PASS | `t=13.510 menu panel open`。截圖：`zh-Hant` 打勾並反白，「關閉」不在畫面內 |
| 往上回到「關閉」（720） | PASS | 截圖：清單回到最上方，「關閉」反白。`t=22.501 subtitles=關閉 via=menu-key` |
| 全螢幕的同一組操作 | PASS | `t=28.511 ... fullscreen=true via=F`。`t=40.001 subtitles=zh-Hant via=menu-key`，`t=51.000 subtitles=關閉 via=menu-key`。截圖：開面板時「關閉」在第 1 列。到底時第 1 列是 `fr-FR`，`zh-Hant` 反白 |
| 滾輪捲到最下方，「關閉」不在畫面內（全螢幕） | PASS | `wheel=1600,500,-3000`。截圖：`zh-Hant` 完整可見，右邊有捲動條，「關閉」不在畫面內。`nl` 的反白是滑鼠 hover |
| 滾輪捲到最下方，「關閉」不在畫面內（720） | PASS | 另跑 1 次 `test-play 20`：`1:sub=off;2:key=a;3:move=990,400;3.5:wheel=990,400,-3000;4.5:shot=...`。截圖：`zh-Hant` 完整可見，右邊有捲動條，「關閉」不在畫面內（第 1 列是 `ms`）。`sv` 的反白是滑鼠 hover。見下方說明 |
| 「台灣用語」開關 | PASS | 所有截圖都固定在清單下方 |
| `cargo test` | PASS | 引用 rc 的 `cargo test`（`docs/releases/v0.5.0-rc.1.log`）：`player_menu::tests::close_is_first_list_row`、`keys_to_close_scroll_to_top`、`new_menu_scrolls_to_its_item`、`focus_in_view`、`list_height_limit`、`scroll_only_when_needed` 都是 ok |
| 結束碼與 `panic` | PASS | 2 次結束碼都是 0，`panic` 0 行，沒有 `bad item` |

- 照合併時的座標 `wheel=1080,400,-3000` 在 720 執行時，清單沒有捲動（截圖仍是最上方，「關閉」打勾）。原因：UX-STYLE-PLAYER 之後面板的位置改變（音軌與字幕按鈕現在是 `panel=1052,646..1096,690`）。截圖中，720 的面板右緣約在 x 1095，字幕清單的右緣約在 x 1070。x 1080 在清單外面，滾輪沒有作用在清單上。改用 x 990（清單內）後，捲動正常。這是腳本座標的問題，不是程式的缺陷。
- 和合併時的截圖不同：720 到底時，標題下方第 1 列是 `ms`（合併時是 `lv`）。面板的高度在 UX-STYLE-PLAYER 後改變，可見的列數不同。不在驗收條件內。
- 截圖判讀後已刪除。

## v0.5.0-rc.2

- **版本：** v0.5.0-rc.2（`a5726faa`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `06c2093d36dfa860`）
- **判定：** 引用 v0.5.0-rc.1 的結果（上一節）。
- **日期：** 2026-12-18
- **理由：** rc.1 到 rc.2 只多 1 個 commit `a5726faa`（DEF-NAVBAR-HIGHLIGHT）。它只改 `src/browse.rs`（1 行）與 `src/browse_home.rs`（詳細頁的導覽列反白）。本任務的驗收不含導覽列反白，所以沒有重跑。
- **rc.2 的 `cargo test`：** `docs/releases/v0.5.0-rc.2.log`，lib `812 passed; 0 failed; 4 ignored`，`omniplay` 執行檔 24 passed。

### 帳號實測（2026-12-18，租約 NF-ACCT-1218）

- **執行檔：** `~/.local/bin/omniplay-rc`（v0.5.0-rc.2，sha256 開頭 `06c2093d36dfa860`）。
- **播放：** 18:35～18:37，1 次。`tools/nflease.py run -- tools/headless.sh omniplay-rc play 81205851`，設 `OMNIPLAY_NO_AUDIO=1`、`NFVIEW_SEEK_TRACE=1`、`NFVIEW_UI_LAYOUT=1`。
- **腳本：** `20:seek=600;35:seek=1200;50:seek=300;65:key=space;67:seek=900;72:key=space;80:key=a;82:wheel=990,400,-3000;84.5:wheel=990,400,3000;87:key=a;89:key=down;89.5:key=down;91:key=up;91.5:key=up;95:key=q`
- **license：** `license ok` 1 次，`license released` 1 次（`release_ms=433`）。E123 0 行，`panic` 0 行。
- **判定：** 服務的字幕清單 PASS。

| 項目 | 判定 | 證據 |
|---|---|---|
| 服務的字幕清單 | PASS | `subtitle menu: 關閉 zh-Hant zh-Hans en ja`。「關閉」是第 1 項 |
| 開面板 | PASS | `t=80.003 menu panel open focus=Subs ... (current zh-Hant)` |
| 滾輪 | 不適用 | 這部片只有 5 列，清單不用捲動。`wheel=990,400,±3000` 之後沒有錯誤，`menu panel closed via=A` |

- 帳號實測不截圖，所以清單的畫面位置只用 log 判讀。

## v0.5.0-rc.3

- **版本：** v0.5.0-rc.3（`d5867fa3`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `d65df4a29211b955`）
- **判定：** 引用上一節 v0.5.0-rc.2 的結果。
- **日期：** 2026-12-18
- **理由：** rc.2 到 rc.3 只多 1 個 commit `d5867fa3`（DEF-BACK-SHRINK）。它只改 `src/ui.rs`（視窗最大化時不拖動）與 `docs/usage.md`（1 行）。照 `handoff/RC-v0.5.0-pm.md` 第 12 節，沒有重跑。
- **rc.3 的 `cargo test`：** `docs/releases/v0.5.0-rc.3.log`，lib `813 passed; 0 failed; 4 ignored`，`omniplay` 執行檔 24 passed。
