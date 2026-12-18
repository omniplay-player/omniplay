# qa 報告：UX-PLAYFLOW

- **Issue：** #262
- **說明：** 合併時沒有 qa 報告。本檔從 v0.5.0-rc.1 的 rc 重測開始。

## v0.5.0-rc.1 重測

- **版本：** v0.5.0-rc.1（`0121c5a4`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `af6eb69ae0a11b30`）
- **判定：** PASS（合併時驗收的範圍。REQ-BRW-022 (4) 引用 DEF-PLAY-END-MOVIE 的 rc 報告，也是 PASS）
- **日期：** 2026-12-17 23:45
- **執行環境：** 暫時的 HOME 與 XDG_*，主 tree 的 tools/headless.sh，`OMNIPLAY_NO_AUDIO=1`。`NFVIEW_UI_LAYOUT=1`，`browse --fake tests/fixtures/browse`（rc commit 的假資料）。load（1 分鐘值）8.22～13.55。
- **方法：** 照 `docs/test-reports/UX-PLAYFLOW.md` 的腳本，最後多送 1 次 `key=q`：`2:key=enter;4:key=right;4.3:key=right;4.6:key=right;4.9:key=right;5.5:key=enter;7:tap=1086,92;8:key=down;8.3:key=right;8.6:key=right;9:key=enter;11:tap=60,400;12:key=enter;14:key=escape;15:key=q;17:key=q`

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| 「繼續觀看」第 5 張按 `Enter` | PASS | `t=4.900 focus row=0 col=4`，`t=5.500 page=details open id=81030 kind=movie`。整段沒有 `play request` |
| 關閉按鈕（`tap=1086,92`） | PASS | `t=7.035 page=home back top=0`，`t=7.035 focus row=0 col=4` |
| 點詳細頁外面（`tap=60,400`） | PASS | `t=9.000 page=details open id=81021`，`t=11.036 page=home back top=0`，`focus row=1 col=2` |
| `Esc` | PASS | `t=12.004 page=details open id=81021`，`t=14.000 page=home back top=0`，`focus row=1 col=2` |
| `cargo test` | PASS | 引用 rc 的 `cargo test`（`docs/releases/v0.5.0-rc.1.log`）：`browse_details::tests::continue_watching_opens_details ... ok`，`browse_details::tests::click_outside_closes ... ok` |
| 結束碼與 `panic` | PASS | `t=15.000 quit via=Q`，結束碼 0，`panic` 0 行 |

- 第 0 列是「繼續觀看」：log 有 `progress row=0 col=0 id=81034 pct=5.0` 到 `col=3 ... pct=20.0`。
- 結果和合併時的測試報告相同（id、列與欄、`top=0`）。
- 沒有重測：REQ-BRW-022 (1)～(3)、REQ-BRW-024（播放、返回、`Esc`、`Q`）。合併時也沒有重測，以 PR #268 為準。
- REQ-BRW-022 (4)：合併時記成已知的 FAIL。DEF-PLAY-END-MOVIE（0.5.0 的目標任務）修正了這一項。rc 的確認引用 `docs/qa/DEF-PLAY-END-MOVIE.md` 的「v0.5.0-rc.1 重測」，同一個執行檔：
  - 1 (1)：電影 81065 播到結尾，`t=1.500 ended` 與 `t=1.500 post-play screen shown` 同一個時間。
  - 1 (2)：`t=12` 與 `t=72` 的 2 張截圖逐位元組相同，沒有 `page=details`。
  - 1 (3)：點「返回瀏覽」，`t=73.058 play end id=81065 via=post-play-click license released`，同一個時間 `page=details back from play id=81065`。
  - 判定：PASS（pm 的 `handoff/RC-v0.5.0-pm.md` 第 9 節）。

## v0.5.0-rc.2

- **版本：** v0.5.0-rc.2（`a5726faa`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `06c2093d36dfa860`）
- **判定：** 引用 v0.5.0-rc.1 的結果（上一節）。
- **日期：** 2026-12-18
- **理由：** rc.1 到 rc.2 只多 1 個 commit `a5726faa`（DEF-NAVBAR-HIGHLIGHT）。它只改 `src/browse.rs`（1 行）與 `src/browse_home.rs`（詳細頁的導覽列反白）。本任務的驗收不含導覽列反白，所以沒有重跑。
- **rc.2 的 `cargo test`：** `docs/releases/v0.5.0-rc.2.log`，lib `812 passed; 0 failed; 4 ignored`，`omniplay` 執行檔 24 passed。

## v0.5.0-rc.3

- **版本：** v0.5.0-rc.3（`d5867fa3`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `d65df4a29211b955`）
- **判定：** 引用上一節 v0.5.0-rc.2 的結果。
- **日期：** 2026-12-18
- **理由：** rc.2 到 rc.3 只多 1 個 commit `d5867fa3`（DEF-BACK-SHRINK）。它只改 `src/ui.rs`（視窗最大化時不拖動）與 `docs/usage.md`（1 行）。照 `handoff/RC-v0.5.0-pm.md` 第 12 節，沒有重跑。
- **rc.3 的 `cargo test`：** `docs/releases/v0.5.0-rc.3.log`，lib `813 passed; 0 failed; 4 ignored`，`omniplay` 執行檔 24 passed。
