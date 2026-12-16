# qa 報告：DEF-TEST-EXIT

- **Issue／PR：** issue #142，PR #144（合併 commit `58846d6`）
- **版本：** `58846d6`，用 `git archive` 取出，在 scratchpad build（07:53）。不是 rc。
- **日期：** 2026-12-15 07:51～08:08
- **執行環境：** 每次都用暫時的 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME`，經主 tree 的 `tools/headless.sh`。只用 Sintel、Angel One 與 `--fake`。stderr 每行加上收到的時間，用來算到程序結束的秒數。
- **結論：** PASS（REQ-PLAY-087 的驗收 (1)～(5)，issue 補充 1～4）。

## 結果

| 條件 | 結果 | 證據 |
|---|---|---|
| (1) `test-play 60` | PASS | 結束碼 1。`playback error shown; closing in 3 s (exit_on_error)` 到程序結束 3.13 s。有 `license end`。stderr 有 `Error: playback stopped: 影片連續 3 個片段解碼失敗，已停止播放。…` |
| (2) `test-hls cenc 60` | PASS | 結束碼 1。錯誤到程序結束 3.04 s。有 `license end`。stderr 訊息和 (1) 相同 |
| (2) `test-video 60` | PASS | 結束碼 1。stderr 的 `decoder error: 影片連續 3 個片段解碼失敗…` 到程序結束 3.19 s。有 `license end`。之後 `[test-video] closing after the decoder error`、`Error: decoder failed (cause printed above)` |
| (3) `test-play 20` | PASS | 不設變數，結束碼 0 |
| (4) `play --fake` | PASS | `NFVIEW_FAKE_E123=99`。log 有 E123 的訊息。第 30 秒程序仍在執行。第 35 秒 `quit via=Q` 後結束。沒有 `exit_on_error` 的 log。結束碼 1，是改前就有的行為（PR #144 內文） |
| (5) regress | PASS | 依 platform 的結果：`--base <072b4a4 的結果>`，`summary pass=16 diff=0`，`load_max=2.90 lowload=1`。qa 的 1 次也是 `summary pass=16 diff=0`，但 `lowload=0`（load_max 4.26），只記錄，不採用 |
| 補充 3 單元測試 | PASS | `ui::tests::error_exit_closes_after_three_seconds_only_when_on ... ok` |
| 補充 4 `cargo test`、clippy | PASS | `310 passed; 0 failed; 1 ignored`（合併前 309）。clippy 依 platform 的結果：exit 0 |

- (2) 的指令範圍：`omniplay --help` 開發用段中，開視窗播放的是 `test-play`、`test-hls`、`test-video`，3 個都測了。`test-audio`、`test-seek` 不開視窗。`test-subs-render` 只畫字幕，不播放。
- `test-video` 的訊息格式和其他 2 個不同（`decoder error:` 開頭），但內容是同一則 REQ-PLAY-083 的停止訊息。

## 原始資料

- 記錄：scratchpad 的 `dte.log`、`dte/tp.log`、`dte/hls.log`、`dte/tv.log`、`dte/e123.log`、`dte/test.log`、`dte/regress.txt`。
- 腳本：scratchpad 的 `dte.sh`。

## v0.4.0-rc.1 重測

- **版本：** v0.4.0-rc.1（`526e24b`）
- **執行檔：** `~/.local/bin/omniplay-rc`（`/home/foxdie/.local/opt/omniplay/v0.4.0-rc.1/omniplay`，sha256 開頭 `7948add908d8798e`）
- **判定：** PASS（不用帳號的範圍）
- **日期：** 2026-12-17 00:37～00:40
- **執行環境：** 每次都用新的暫時 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME`，設 `OMNIPLAY_NO_AUDIO=1`，經主 tree 的 `tools/headless.sh`。只用 Sintel、Angel One 與 `--fake`。解碼錯誤用 `NFVIEW_INJECT_DECODE_ERR=5,6,7` 注入。stderr 每行加上收到的時間，用來算到程序結束的秒數。load 23.70～25.78。

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| (1) `test-play 60` | PASS | 結束碼 1。`playback error shown; closing in 3 s (exit_on_error)` 到程序結束 3.06 s。有 `license end`。stderr 有 `Error: playback stopped: 影片連續 3 個片段解碼失敗，已停止播放。…` |
| (2) `test-hls cenc 60` | PASS | 結束碼 1。錯誤到程序結束 3.06 s。有 `angel-hls: license end`。stderr 訊息和 (1) 相同 |
| (2) `test-video 60` | PASS | 結束碼 1。stderr 的 `decoder error: 影片連續 3 個片段解碼失敗…` 到程序結束 3.07 s。有 `license end`。之後 `[test-video] closing after the decoder error`、`Error: decoder failed (cause printed above)` |
| (3) `test-play 20` | PASS | 不設變數，結束碼 0。log 有 `playback over; closing` |
| (4) `play --fake` | PASS | `NFVIEW_FAKE_E123=99`。log 有 E123 的訊息。第 30 秒程序仍在執行。第 35 秒 `quit via=Q` 後結束。`exit_on_error` 的 log 0 行。結束碼 1，和 main 驗收時相同 |
| (5) regress | PASS | qa-2 的 rc regress：`summary pass=16 diff=0`，`load_max=35.45 lowload=1`（`--max 99 --hold 1`，`--base` 是 platform 的 m187 結果） |
| 補充 3 單元測試 | PASS | `ui::tests::error_exit_closes_after_three_seconds_only_when_on`：rc 的 `cargo test --release --locked`（platform，`docs/releases/v0.4.0-rc.1.log`，`526e24b`）：lib 587 passed，0 failed，4 ignored。omniplay bin 19 passed。rc 沒有跑 clippy，clippy 以合併時 platform 的結果為準 |
| 補充 4 `cargo test`、clippy | PASS | rc 的 `cargo test --release --locked`（platform，`docs/releases/v0.4.0-rc.1.log`，`526e24b`）：lib 587 passed，0 failed，4 ignored。omniplay bin 19 passed。rc 沒有跑 clippy，clippy 以合併時 platform 的結果為準 |

- rc 執行檔的 core dump：0 個。
- 記錄：`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/1a420cf8-135d-4922-a2ee-592406c46d2f/scratchpad/A/rt2.log`、同目錄的 `rt2/`。腳本是同目錄的 `rt2.sh`。
