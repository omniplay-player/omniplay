# qa 報告：DEF-PLAY-BACK

- **Issue／PR：** issue #137，PR #140（合併 commit `179df31`）
- **版本：** main（含 `179df31`）。build 到 scratchpad 的另一個 target 目錄（06:40:07）。不是 rc。
- **日期：** 2026-12-15 06:40～06:55
- **執行環境：** 每次都用暫時的 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME`（lead 決定 77），經主 tree 的 `tools/headless.sh`，`NFVIEW_UI_LAYOUT=1`。只用 `--fake` 與 Sintel，沒有用 Netflix。截圖用 `NFVIEW_UI_SCRIPT` 的 `shot=`（程式內部的畫面，不是桌面截圖），存在 scratchpad，不進 repo。
- **結論：** PASS（REQ-BRW-024 的驗收 (1)～(5)，issue #137 的補充 1～6）。

## 結果

| 條件 | 結果 | 證據 |
|---|---|---|
| (1) 視窗的按鈕 | PASS | `[ui] layout` 有 `back=16,16..192,56`。截圖 `win.png`（1280x720）：左上角有深灰底的按鈕，白字「← 返回（Esc、Q）」。只有左箭頭與文字，沒有服務名稱、logo 與品牌色。視窗模式的控制列一直顯示，按鈕也一直顯示 |
| (1) 全螢幕的按鈕 | PASS | 截圖 `fs.png`（1920x1080）：按鈕在左上角，位置相同。滑鼠停 3 秒後 `bar hidden (idle 3005ms)`。之後的截圖 `fs-hidden.png` 沒有按鈕，也沒有控制列 |
| (2) 按「返回」（補充 1） | PASS | `tap=104,36`（`back=` 的中心）。log 依序是 `back via=button`、`play end id=95034000 via=button license released report_ms=0 release_ms=5`、`page=details back from play id=81034`。從 tap（t=12.000）到回到詳細頁（t=12.054）54 ms。結束碼 0 |
| (2) 全螢幕按「返回」（補充 2） | PASS | `tap` 先讓控制列顯示：`bar shown (idle 0ms)`。之後 `back via=button`、`license released release_ms=5`、`page=details back from play id=81034`。log 沒有 `fullscreen=false` 行（lead 已接受）。回到詳細頁後的截圖 `fs-after.png` 是 1280x720，已離開全螢幕 |
| (3) 詳細頁按 `Esc` | PASS | 2 次都是 `page=home back` |
| (4) `Q` | PASS | `back via=Q`、`play end ... via=Q license released release_ms=3`、`page=details back from play`、`page=home back` |
| (4) `Esc`（補充 4 情況 A） | PASS | `back via=Esc`、`play end ... via=Esc license released release_ms=5`、`page=details back from play`、`page=home back`、`quit via=Q`。和 triage 的 rc.1 結果相同 |
| (4) 全螢幕 2 次 `Esc`（補充 4 情況 B） | PASS | `fullscreen=true via=F`、`fullscreen=false via=Esc`、`back via=Esc`、`license released release_ms=6`、`page=details back from play`。和 triage 的 rc.1 結果相同 |
| (5) 不是嵌入時不顯示（補充 3） | PASS | `test-play 8` 與 `play --fake` 的 `[ui] layout` 都沒有 `back=`。截圖 `tp.png`、`playfake.png` 左上角沒有按鈕 |
| 補充 6 regress | PASS | `--base <main af4065b 的結果>`：`summary pass=16 diff=0`，`load_max=2.59 lowload=1` |
| 補充 6 `cargo test`、clippy | PASS | 依 platform 的結果（`docs/test-reports/DEF-PLAY-BACK.md`）：lib 284 passed（合併前 283），clippy exit 0 |

- 補充 5 的截圖：PR #140 附的截圖由 review 檢查。qa 另外用 main 的 build 截了 6 張，結果同上。
- 補充 7（v0.3.0 上 pick 的驗證）：在 hotfix 時由 platform 處理，qa 沒有測。

## 原始資料

- 記錄與截圖：scratchpad 的 `pb.log`、`pb/*.log`、`pb/*.png`、`pb/regress.txt`。
- 腳本：scratchpad 的 `pb.sh`。

## v0.3.1-rc.1 實測

- **版本：** v0.3.1-rc.1（`fa3da49`，DEF-PLAY-BACK 是 `5551de6`）
- **執行檔：** `~/.local/bin/nfview-rc`（`/home/foxdie/.local/opt/nfplay/v0.3.1-rc.1/nfview`）
- **日期：** 2026-12-15 17:14～19:11
- **執行環境：** 每次都用暫時的 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME`，經主 tree 的 `tools/headless.sh`，`NFVIEW_UI_LAYOUT=1`。只用 `--fake` 與 Sintel，沒有用 Netflix。截圖用 `NFVIEW_UI_SCRIPT` 的 `shot=`，不進 repo。
- **結論：** PASS（REQ-BRW-024 的驗收 (1)～(5)，issue #137 的補充 1～4、6）。

| 條件 | 結果 | 證據 |
|---|---|---|
| (1) 視窗的按鈕 | PASS | `[ui] layout` 有 `back=16,16..192,56`。截圖 `win.png`（1280x720）：左上角有深灰底的按鈕，白字「← 返回（Esc、Q）」。沒有服務名稱、logo 與品牌色 |
| (1) 全螢幕的按鈕 | PASS | `fs.png`（1920x1080）：按鈕在左上角。`bar hidden (idle 3005ms)` 之後的 `fs-hidden.png` 沒有按鈕，也沒有控制列 |
| (2) 按「返回」（補充 1） | PASS | `tap=104,36`：`back via=button`、`play end id=95034000 via=button license released release_ms=8`、`page=details back from play id=81034`。結束碼 0 |
| (2) 全螢幕按「返回」（補充 2） | PASS | `bar shown (idle 0ms)`、`back via=button`、`license released release_ms=9`、`page=details back from play`。`fs-after.png` 是 1280x720，已離開全螢幕 |
| (3) 詳細頁按 `Esc` | PASS | win、fs、A、Q 4 次都是 `page=home back` |
| (4) `Q` | PASS | `back via=Q`、`play end ... via=Q license released release_ms=16`、`page=details back from play`、`page=home back` |
| (4) `Esc`（補充 4 情況 A） | PASS | `back via=Esc`、`license released release_ms=9`、`page=details back from play`、`page=home back`、`quit via=Q` |
| (4) 全螢幕 2 次 `Esc`（補充 4 情況 B） | PASS | `fullscreen=true via=F`、`fullscreen=false via=Esc`、`back via=Esc`、`license released release_ms=12`、`page=details back from play` |
| (5) 不是嵌入時不顯示（補充 3） | PASS | `test-play 8` 的 `[ui] layout` 沒有 `back=`。截圖 `tp.png` 左上角沒有按鈕 |
| 補充 6 regress | PASS | rc 的 `--base <v0.3.0-rc.1 的結果>`：`summary pass=16 diff=0`。2 版都是 `lowload=0`（`load_max` 4.46、7.79），依決定 79 採用 |
| 補充 6 `cargo test` | PASS | 依 platform 的 rc log：lib 279 passed，0 failed。`browse::tests::details_back_keeps_focus_and_seasons_switch` ok |

- 6 次執行的結束碼都是 0。
- 這次沒有跑 `play --fake`。main build 已確認（見上方）。

原始資料：scratchpad 的 `rc031.log`、`rc031/pb-*.log`、`rc031/pb-*.out`、`rc031/*.png`（本機，沒有 commit）。腳本是 `rc031.sh`。

## v0.4.0-rc.1 重測

- **版本：** v0.4.0-rc.1（`526e24b`）
- **執行檔：** `~/.local/bin/omniplay-rc`（`/home/foxdie/.local/opt/omniplay/v0.4.0-rc.1/omniplay`，sha256 開頭 `7948add908d8798e`）
- **判定：** PASS（不用帳號的範圍）
- **日期：** 2026-12-17 00:36～00:38
- **執行環境：** 每次都用新的暫時 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME`，`OMNIPLAY_NO_AUDIO=1`，`NFVIEW_UI_LAYOUT=1`，經主 tree 的 `tools/headless.sh`。只用 `--fake`（`526e24b` 的 `tests/fixtures/browse`）與 Sintel。截圖用 `NFVIEW_UI_SCRIPT` 的 `shot=`，不進 repo。load 約 30～36。
- **腳本的改動：** rc 的 `browse --fake` 啟動時先顯示設定檔選單。所以腳本在 2 秒多按 1 次 `Enter`（選設定檔），4 秒開詳細頁，6 秒開始播放。之後的時間和 main 驗收時相同。

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| (1) 視窗的按鈕 | PASS | `[ui] layout` 有 `back=16,16..192,56`。截圖 `win.png`（1280x720，控制列顯示時）：左上角有深灰底的按鈕，白字「← 返回（Esc、Q）」。沒有服務名稱、logo 與品牌色 |
| (1) 全螢幕的按鈕 | PASS | `fs.png`（1920x1080）：按鈕在左上角，全螢幕的 layout 也是 `back=16,16..192,56`。`bar hidden (idle 3006ms)` 之後的 `fs-hidden.png` 沒有按鈕，也沒有控制列 |
| (2) 按「返回」（補充 1） | PASS | `tap=104,36`：`bar shown (idle 0ms)`、`back via=button`、`play end id=95034000 via=button license released report_ms=0 release_ms=10`、`page=details back from play id=81034`。結束碼 0 |
| (2) 全螢幕按「返回」（補充 2） | PASS | `bar shown (idle 0ms)`、`back via=button`、`license released report_ms=0 release_ms=19`、`page=details back from play`。`fs-after.png` 是 1280x720，已離開全螢幕 |
| (3) 詳細頁按 `Esc` | PASS | win、fs、A、Q 4 次都是 `page=home back` |
| (4) `Q` | PASS | `back via=Q`、`play end ... via=Q license released report_ms=1 release_ms=10`、`page=details back from play`、`page=home back` |
| (4) `Esc`（補充 4 情況 A） | PASS | `back via=Esc`、`license released report_ms=2 release_ms=22`、`page=details back from play`、`page=home back`、`quit via=Q` |
| (4) 全螢幕 2 次 `Esc`（補充 4 情況 B） | PASS | `fullscreen=true via=F`、`fullscreen=false via=Esc`、`back via=Esc`、`license released report_ms=0 release_ms=22`、`page=details back from play` |
| (5) 不是嵌入時不顯示（補充 3） | PASS | `test-play 8` 與 `play --fake` 的 `[ui] layout` 都沒有 `back=`。截圖 `tp.png`、`playfake.png` 左上角沒有按鈕 |
| 補充 6 regress | PASS | qa-2 的 rc regress：`summary pass=16 diff=0`，`load_max=35.45 lowload=1`（`--max 99 --hold 1`，`--base` 是 platform 的 m187 結果） |
| 補充 6 `cargo test`、clippy | PASS | rc 的 `cargo test --release --locked`（platform，`docs/releases/v0.4.0-rc.1.log`，`526e24b`）：lib 587 passed，0 failed，4 ignored。omniplay bin 19 passed。rc 沒有跑 clippy，clippy 以合併時 platform 的結果為準 |

- 7 次執行的結束碼都是 0。
- 和 main 驗收時不同的地方：視窗模式的控制列在 3 秒沒有操作後隱藏（`bar hidden (idle 3006ms)`），返回按鈕也一起隱藏。main 驗收時視窗模式的控制列一直顯示。這是 UX-BAR（`651e55a`，「auto-hide in a window」）的改動。隱藏時按一下，控制列顯示，同一次按下就執行返回（`bar shown` 後 34 ms 是 `back via=button`）。
- 控制列多了 `back10`、`fwd10`、`panel`、`next`、`episodes` 等按鈕（UX-BAR、UX-NEXT）。返回按鈕的位置不變。

原始資料：scratchpad 的 `D1/func.sh`、`D1/func.log`、`D1/func/pb-*.log`、`D1/func/*.png`（本機，沒有 commit）。
