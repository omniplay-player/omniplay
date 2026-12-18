# qa 報告：UX-SKIP

- **Issue：** #325
- **說明：** 合併時沒有 qa 報告。本檔從 v0.5.0-rc.1 的 rc 重測開始。

## v0.5.0-rc.1 重測

- **版本：** v0.5.0-rc.1（`0121c5a4`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `af6eb69ae0a11b30`）
- **判定：** PASS（假資料的範圍。服務的片頭資料目前一律是 None，沒有帳號實測項目）
- **日期：** 2026-12-17 23:45～23:49
- **執行環境：** 暫時的 HOME 與 XDG_*，主 tree 的 tools/headless.sh，`OMNIPLAY_NO_AUDIO=1`。`NFVIEW_UI_LAYOUT=1`，`browse --fake tests/fixtures/browse`（rc commit 的假資料，`titles-ux-skip.json`）。視窗 1280x720。load（1 分鐘值）13.55～10.37。
- **方法：** 照 `docs/test-reports/UX-SKIP.md` 第 5 步。共用的開頭 `2:key=enter;4:key=slash;5:text=片頭測試電影;8:key=down;9:key=enter;12:key=enter`。
  - a（按 `Enter`）：加 `16:key=enter;27:shot=a-btn.png;28:key=enter;31:shot=a-after.png;34:key=q;37:key=q;40:key=q`
  - b（點按鈕）：加 `27:tap=1166,570;32:key=q;35:key=q;38:key=q`
  - c（不操作）：加 `60:key=q;63:key=q;66:key=q`
  - d（沒有片頭）：搜尋「沒有片頭」，其他同開頭，加 `76:key=q;79:key=q;82:key=q`
  - 腳本的時間是 browse 的時間。`[ui] t=` 是播放器的時間。

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| 1. 出現 | PASS | a、b、c 都有 `[ui] skip intro: 10-40s`。按鈕在位置 `show=10.003`、`10.001`、`10.001` 秒出現，1 秒內 |
| 1. 按 `Enter` 跳過 | PASS | a：`skip intro hide=14.031 reason=skip`，`seek via=skip-intro-Enter target=40.000 from=14.031`，`seek frame shown pts=40.000 bar=0:40 pos=40.000`。誤差 0 |
| 1. 點按鈕跳過 | PASS | b：`skip intro hide=12.665 reason=skip`，`seek via=skip-intro-click target=40.000 from=12.665`，`seek frame shown pts=40.000 ... pos=40.000`。誤差 0，沒有 `pause via=click` |
| 1. 不操作 | PASS | c：`skip intro hide=40.000 reason=end`，41 秒前消失 |
| 1. 沒有片頭 | PASS | d：見下方 |
| 2. 按鈕沒顯示時按 `Enter` | PASS | a 的 `t=16.000 script key=enter` 在 `t=11.462 skip intro show=10.003` 之前（log 第 120 行與第 131 行），沒有產生 `seek` 行。整段只有 1 行 `seek via=`（`skip-intro-Enter`） |
| 2. 截圖 | PASS | a 的 `a-btn.png`（1280x720）：按鈕在 x 1076～1255、y 550～589，右下。只有文字「跳過片頭（Enter）」，底色 rgb(55, 55, 55)，邊框 `E1E1E1`。紅色像素（R>150、G<100、B<100）0 |
| 2. 只用按鍵 | PASS | a 只用 `key=` 與 `text=` 操作，跳到 40.000 秒 |
| 3. 單元測試 | PASS | 引用 rc 的 `cargo test`（`docs/releases/v0.5.0-rc.1.log`）：`player_skip::tests::intro_range`、`shows_in_the_intro_and_hides_at_the_end`、`no_intro_no_button`、`skip_goes_to_the_end_once`、`enter_only_while_shown`，`browse::tests::skip_intro_from_fixture` 都是 ok |
| log | PASS | 每次都有 `play end id=89501 via=Q license released`，之後 `quit via=Q`，結束碼 0，`panic` 0 行 |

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
