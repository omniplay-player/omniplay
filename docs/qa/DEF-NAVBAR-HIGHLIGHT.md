# qa 報告：DEF-NAVBAR-HIGHLIGHT

- **Issue：** #340（PR #341）
- **合併 commit：** main `7143b3d8`。release 線 `a5726faa`（pick 自 `64c5e437`，lead 決定 117）。
- **日期：** 2026-12-18
- **方式：** 驗收 2。用 qa 發現缺陷時的腳本，從節目、按照語言瀏覽、首頁 3 種頁面開詳細頁。
  - 指令是 `browse --fake tests/fixtures/browse`，加主 tree 的 `tools/headless.sh`。視窗 1280x720。
  - 每次用新的暫時 `HOME` 與 4 個 `XDG_*`。設 `OMNIPLAY_NO_AUDIO=1` 與 `NFVIEW_UI_LAYOUT=1`。只用假資料。
  - 每次截 3 張圖：a 是頁面，b 是剛開的詳細頁（滑鼠還在點選的位置），c 是滑鼠移到 `640,700` 之後的詳細頁。
  - 截圖只在 qa scratchpad，判讀後刪除。

| 頁面 | 腳本 |
|---|---|
| 節目 | `2:key=enter;4:tap=132,26;6.5:shot;7:key=down;7.5:key=enter;9.5:shot;10:hover=640,700;11:shot;12:key=escape;13:key=q;14:key=q` |
| 按照語言瀏覽 | 同上，`tap=530,26` |
| 首頁 | `2:key=enter;4:key=down;6.5:shot;7:key=enter;9.5:shot;10:hover=640,700;11:shot;12:key=escape;13:key=q;14:key=q` |

## 結果（main `7143b3d8`）：PASS

執行檔用 `git archive` 取出後 build，大小 31162488 bytes，和 platform 的報告相同。

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| 2. 從節目開詳細頁 | PASS | `t=7.500 page=details open id=81091 kind=show`。layout：`items=back home shows:sel movies ...`。截圖 c 只有「節目」反白 |
| 2. 從按照語言瀏覽開 | PASS | `t=7.501 page=details open id=81112 kind=show`。layout：`items=back home shows movies new my languages:sel ...`。截圖 c 只有「按照語言瀏覽」反白 |
| 2. 從首頁開 | PASS | `t=7.000 page=details open id=81014 kind=movie`。layout：`items=back home:sel shows ...`。截圖 c 只有「首頁」反白 |
| 截圖的顏色（c，y=40） | PASS | 節目：「首頁」11、「節目」60。語言：「按照語言瀏覽」65，其他 11。首頁：「首頁」51，其他 0 |
| log | PASS | 3 次執行結束碼都是 0，`panic` 0 行。`quit via=Q` |

- 截圖 b 的「首頁」有較暗的底色。原因是滑鼠還停在點選「節目」的位置，開詳細頁後這個位置變成「首頁」。這是滑鼠停留的底色，不是反白。截圖 c 移開滑鼠後就沒有了。這和 PR #341 寫的根因相同。
- 同一個腳本用 rc.1（`0121c5a4`）對照：移開滑鼠後，從節目、語言頁開的詳細頁都沒有反白，從首頁開的有「首頁」反白。qa 在 rc.1 看到的「錯一格」是滑鼠停留的底色。

## v0.5.0-rc.2 重測

- **版本：** v0.5.0-rc.2（`a5726faa`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `06c2093d36dfa860`）
- **判定：** PASS
- **日期：** 2026-12-18 00:36
- **執行環境：** 同上面的腳本與環境。假資料取自 `a5726faa`。負載 load1 是 20.72。

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| 2. 從節目開詳細頁 | PASS | `t=7.500 page=details open id=81091 kind=show`。截圖 c：「返回」之後，只有「節目」反白（y=40 的值：「首頁」30、「節目」90） |
| 2. 從按照語言瀏覽開 | PASS | `t=7.500 page=details open id=81112 kind=show`。截圖 c 只有「按照語言瀏覽」反白（90，其他 30） |
| 2. 從首頁開 | PASS | `t=7.000 page=details open id=81014 kind=movie`。截圖 c 只有「首頁」反白（90，其他 30） |
| 3. 單元測試 | PASS | 引用 rc.2 的 `cargo test`（`docs/releases/v0.5.0-rc.2.log`）：`browse_home::tests::bar_details_highlight ... ok`。lib `812 passed; 0 failed; 4 ignored`，`omniplay` 執行檔 24 passed |
| log | PASS | 3 次執行結束碼都是 0，`panic` 0 行 |

- rc.2 是 0.5.0 的樣式（UX-STYLE-HOME 是 0.6.0），所以頂端列的樣式和 main 不同。反白的位置相同。

## 原始資料

- qa scratchpad 的 `navhl/run.sh` 與各次的 log（本機，沒有 commit）。截圖判讀後已刪除。

## v0.5.0-rc.3

- **版本：** v0.5.0-rc.3（`d5867fa3`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `d65df4a29211b955`）
- **判定：** 引用上一節 v0.5.0-rc.2 的結果。
- **日期：** 2026-12-18
- **理由：** rc.2 到 rc.3 只多 1 個 commit `d5867fa3`（DEF-BACK-SHRINK）。它只改 `src/ui.rs`（視窗最大化時不拖動）與 `docs/usage.md`（1 行）。照 `handoff/RC-v0.5.0-pm.md` 第 12 節，沒有重跑。
- **rc.3 的 `cargo test`：** `docs/releases/v0.5.0-rc.3.log`，lib `813 passed; 0 failed; 4 ignored`，`omniplay` 執行檔 24 passed。

## v0.6.0-rc.1

- **版本：** v0.6.0-rc.1（`ac350aa67`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `cfbbd0cc7c7c384a`）
- **判定：** 引用 v0.5.0-rc.3 的結果（上一節，PASS）。
- **日期：** 2026-12-21
- **理由：** 本任務已在 v0.5.0 出版。照 `handoff/RC-v0.6.0-pm.md` 第 2 節第 3 點，不重跑。
- **rc.1 的 `cargo test`：** `docs/releases/v0.6.0-rc.1.log`，lib `925 passed; 0 failed; 4 ignored`，`omniplay` 執行檔 24 passed。
