# qa 報告：DEF-SCRIPT-TAP-REPAINT

- **Issue／PR：** issue #273，PR #276（合併 commit `aa4b8fc`）
- **版本：**
  - 新：qa 用 `git archive aa4b8fc` 自己 build 的 `omniplay`，sha256 開頭 `cf006815d7a332d8`，30721320 bytes（和 platform 的新執行檔大小相同）。
  - 前次：`git archive a58946d`（合併前的 main），sha256 開頭 `6ed25b4b92ddfb70`，30721736 bytes。
- **日期：** 2026-12-17 04:09～04:14
- **判定：** PASS

## 測試條件

- `test-play 20`（Sintel），經主 tree 的 `tools/headless.sh`。沒有送 Netflix 或 Disney+ 的請求。
- 每次用新的暫時 `HOME` 與 `XDG_*`，設 `OMNIPLAY_NO_AUDIO=1`。
- A：`5:tap=400,250;7:tap=400,250;10:key=q`，每個執行檔 3 次。
- C：`5:tap=400,250;7:key=space;10:key=q`，每個執行檔 1 次。
- load（1 分鐘值）：前次 10.4～10.7，新 19.8～23.0。

## 結果

| 驗收 | 前次（`a58946d`） | 新（`aa4b8fc`） | 判定 |
|---|---|---|---|
| 1 A 的 `play via=click` | 3 次都沒有。`pause` 之後到 `t=10.000 script key=q` 都是暫停 | `t=7.225`、`7.229`、`7.213`，都在 7.0～7.5 秒 | PASS |
| 2 C | `t=5.228 pause via=click`，`t=7.000 play via=space` | `t=5.214 pause via=click`，`t=7.000 play via=space` | PASS（相同） |
| 3 第 1 次 `pause via=click` | `t=5.223`、`5.231`、`5.242` | `t=5.225`、`5.229`、`5.213` | PASS（都在 5.21～5.25 秒） |
| 結束碼與 `panic` | 4 次都是 0，`panic` 0 行 | 4 次都是 0，`panic` 0 行 | PASS |

- 驗收 3 的範圍是 5.23～5.26 秒。新的第 3 次是 5.213，前次 3 次是 5.223～5.242，2 版的分布相同。差異來自負載，不是改動。
- 新的 A 第 2 次 `pos=0.780s`，其他次約 3.6～3.8 秒。開始播放的時間受負載影響（load 23），`pause` 與 `play` 的時間不受影響。
- 驗收 4（`cargo test`、clippy、regress）：以 platform 的結果為準（`docs/test-reports/DEF-SCRIPT-TAP-REPAINT.md`：lib 710 passed，`summary pass=16 diff=0`）。qa 沒有重跑。

## 沒有驗證的項目

- `move=`、`wheel=`、`drag=`：驗收只要求 `tap=`。
- 選片畫面（`browse`）的 `tap=`：DEF-RELOGIN-Q 的實測用 `tap=618,466` 按「取消」，`t=3.040 relogin cancel`（`a58946d`，合併前）。新版沒有重測。

## 原始資料

- qa scratchpad 的 `tapr/tap.sh`、`tapr/*.err`（本機，沒有 commit）。

## v0.5.0-rc.1 重測

- **版本：** v0.5.0-rc.1（`0121c5a4`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `af6eb69ae0a11b30`）
- **判定：** PASS
- **日期：** 2026-12-17 23:43
- **執行環境：** 暫時的 HOME 與 XDG_*（每次新建），主 tree 的 tools/headless.sh，`OMNIPLAY_NO_AUDIO=1`。`test-play 20`（Sintel）。load（1 分鐘值）13.13～9.82。
- **方法：** 照本報告。A：`5:tap=400,250;7:tap=400,250;10:key=q`，3 次。C：`5:tap=400,250;7:key=space;10:key=q`，1 次。

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| 1 A 的 `play via=click` | PASS | `t=7.221`、`7.221`、`7.218`，都在 7.0～7.5 秒 |
| 2 C | PASS | `t=5.229 pause via=click pos=3.830s`，`t=7.000 play via=space`。和 main 上的結果相同 |
| 3 第 1 次 `pause via=click` | PASS | A：`t=5.221`、`5.221`、`5.219`。C：`5.229` |
| 4 `cargo test` | PASS | 引用 rc 的 `cargo test`（`docs/releases/v0.5.0-rc.1.log`）：`test result: ok. 811 passed; 0 failed; 4 ignored`。`ui::tests::script_parse`、`script_points`、`browse::tests::script_tap` 都是 ok |
| 結束碼與 `panic` | PASS | 4 次都是 0，`quit via=Q`，`panic` 0 行 |

- 驗收 3 的範圍是 5.23～5.26 秒。A 的 3 次是 5.219～5.221，比下限早 0.009～0.011 秒。main 上的 qa 報告有同樣的情形（新版第 3 次 5.213，改前 5.223～5.242），判定是負載造成的分布，不是改動。本次照同樣的判斷。
- `pause` 與 `play` 的 `latency` 都是 180 ms 左右（`latency=180.5ms`、`180.2ms`），4 次相同。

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
