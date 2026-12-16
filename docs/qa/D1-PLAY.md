# qa 報告：D1-PLAY

- **Issue／PR：** issue #154，PR #155（合併 commit `25944b4`）
- **版本：** 改前 `efe1e62`（合併 commit 的第 1 個 parent），改後 `25944b4`。2 個版本都用 `git archive` 取出，在 scratchpad 各自 build，之後刪除 target。改後另跑 `cargo test`。畫面數的重跑另外 build 1 次 `25944b4`。不是 rc。
- **日期：** 2026-12-15 12:52～13:43，重跑 16:41～16:53
- **執行環境：** 每次都用暫時的 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME`，經主 tree 的 `tools/headless.sh`。只用公開測試內容（Sintel、Angel One）。qa 沒有對 Disney+ 送請求。
- **結論：** PASS（issue #154 驗收 1～8 中不用帳號的部分）。Disney+ 真實帳號的播放、license、release、進度回報沒有驗證，見最後一節。

## 結果

| 條件 | 結果 | 證據 |
|---|---|---|
| 1 `cargo test` 的假回應 | PASS | `disney_play` 11 個 ok：`playback_url_requests`、`ad_plan_is_refused_before_any_playback_request`、`license_request_and_errors`、`fake_license_errors`、`release_sends_the_end_event`、`progress_start_pause_heartbeat_end_same_id`、`progress_without_start_sends_nothing`、`missing_login_is_auth`、`targets_from_urls_and_ids`、`endpoints_from_config`、`uuid_v4_form` |
| 2 REQ-DSN-017 | PASS | `hls::tests` 的 `audio_same_language_and_format_takes_the_encrypted_one`、`audio_only_clear_in_the_language`、`audio_only_encrypted_in_the_language` ok |
| 3 REQ-DSN-014 錯誤注入 | PASS | `NFVIEW_FAKE_LICENSE_ERR=disney:quota|region|auth test-play 30`：log 有 `license request: fake error (NFVIEW_FAKE_LICENSE_ERR), no request sent`。畫面在 t=0.004～0.005 顯示訊息，3 秒後結束，結束碼 1。`test-hls cenc 30` 的 quota 結果相同。截圖見下表 |
| 3 不存在的種類 | PASS | `disney:bogus`：`[disney] NFVIEW_FAKE_LICENSE_ERR: unknown kind "bogus" (quota, region, auth); not used`，照常播放：`frames: shown=240 dropped=0`，結束碼 0 |
| 4 license 共用函式（privacy mode） | PASS | 暫時目錄：`nfpoc test-license`（5 個 usable）→ `test-hls cbcs 15`（之後有 1 個 `common`）。同一個目錄的 `test-play 30` 與 `test-hls cenc 30` 見下表 |
| 5 REQ-MSV-061 | PASS | qa 的所有 log：`rg 'eyJ|Bearer [A-Za-z0-9]'` 0 筆。`tests/fixtures/disney/` 也是 0 筆 |
| 6 REQ-MSV-064 | PASS | `cargo test` 的 `playback_url_requests` 檢查 UA 有 `Linux`、`Chrome`，沒有 `Android`。`rg -n -i 'android|shield|com.disney.disneyplus' src`：Disney+ 的程式中只有測試的斷言與註解 |
| 7 regress | PASS | 改後 `--base <改前的結果>`：`summary pass=16 diff=0`。改前 `lowload=1`，改後 `lowload=0`（`load_max=4.51`），依 lead 決定 79 採用 |
| 8 測試數量 | PASS | `351 passed; 0 failed; 2 ignored`（改前 334）。clippy 依 platform 的結果：exit 0 |

錯誤畫面（`test-play 30`，t=1.5 s 截圖，1280x720）：

| 種類 | 畫面的文字 |
|---|---|
| quota | 同時播放的裝置數已達上限，已停止播放。請先停止其他裝置上的播放，再重新播放。 |
| region | 這部片在目前所在的地區不能播放，已停止播放。 |
| auth | 登入已失效，已停止播放。請執行 omniplay login disney 重新登入，再重新播放。 |

- 3 張都是黑底中性文字，沒有服務的名稱、標誌、配色。auth 的文字有登入指令 `omniplay login disney`（登入提示）。

privacy mode（條件 4）：

| 指令 | 結束碼 | session 建立 | privacy mode 的 log | `no key` | 畫面 |
|---|---|---|---|---|---|
| `test-play 30` | 0 | 1 次 | `[cdm] service certificate 714 bytes to the same session (privacy mode)` | 0 | `shown=720 dropped=0`，`decode_errors=0` |
| `test-hls cenc 30` | 0 | 1 次 | 同上 | 0 | `shown=750 dropped=0`，`decode_errors=0` |

其他確認：

- `play not-a-title`：結束碼 2，1 行錯誤，列出 Netflix 與 Disney+ 的格式。
- `omniplay --help` 的 `login` 行：`log in (services: netflix, disney)`（PR #152 review 建議 1）。
- 播放端點從 SDK 設定檔讀取，程式中只有登入頁與 origin 2 個網址。沒有新增相依套件。`docs/usage.md` 的 `sttc_lint.mjs`：`0 finding(s)`。

## 沒有驗證的項目

- Disney+ 真實帳號的播放網址、license、release（`license released`）、進度回報、真實錯誤碼（REQ-DSN-010～016 的帳號部分）。要等 Disney+ 登入（DEF-DSN-LOGIN、D1-LOGIN-BROWSER）可用，並由 lead 發放 Disney+ 租約（M4）。
- `play <Disney+ id>` 用執行檔執行：程式在讀登入資料前先取公開登入頁與 SDK 設定檔，會對服務送請求，所以 qa 沒有執行。

## 原始資料

- 記錄：scratchpad 的 `dp.log`、`dp/*.log`、`dp/test-new.log`、`dp/regress-*.log`、`dp2.log`、`dp2/pc-*.log`、`dp2/bogus.log`。
- 截圖（不進 repo）：scratchpad 的 `dp/err-*.png`。
- 腳本：scratchpad 的 `dp.sh`、`dp2.sh`。

## v0.4.0-rc.1 重測

- **版本：** v0.4.0-rc.1（`526e24b`）
- **執行檔：** `~/.local/bin/omniplay-rc`（`/home/foxdie/.local/opt/omniplay/v0.4.0-rc.1/omniplay`，sha256 開頭 `7948add908d8798e`）
- **判定：** PASS（不用帳號的範圍）。帳號實測的判定見本節末的「帳號實測」
- **日期：** 2026-12-17 00:33～00:37
- **執行環境：** 每次用新的暫時 `HOME` 與 `XDG_*`，設 `OMNIPLAY_NO_AUDIO=1`。開視窗的指令加主 tree 的 `tools/headless.sh`。只用公開測試內容（Sintel、Angel One、Axinom）。load 29.87～37.65。沒有對 Disney+ 送請求。

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| 1 `disney_play` 的假回應測試 | PASS | rc 的 `cargo test --release --locked`（platform，`docs/releases/v0.4.0-rc.1.log`，`526e24b`）：lib 587 passed，0 failed，4 ignored。omniplay bin 19 passed。rc 沒有跑 clippy，clippy 以合併時 platform 的結果為準 |
| 2 REQ-DSN-017（`hls::tests` 的音軌選擇） | PASS | rc 的 `cargo test --release --locked`（platform，`docs/releases/v0.4.0-rc.1.log`，`526e24b`）：lib 587 passed，0 failed，4 ignored。omniplay bin 19 passed。rc 沒有跑 clippy，clippy 以合併時 platform 的結果為準 |
| 3 錯誤注入 `test-play 30` quota | PASS | 結束碼 1。log 有 `license request: fake error (NFVIEW_FAKE_LICENSE_ERR), no request sent`。t=0.010 顯示訊息。t=1.5 的截圖和 qa 的截圖逐像素比較：`AE=0` |
| 3 錯誤注入 `test-play 30` region | PASS | 結束碼 1。t=0.059 顯示訊息。截圖 `AE=0` |
| 3 錯誤注入 `test-play 30` auth | PASS | 結束碼 1。t=0.011 顯示訊息，文字有 `omniplay login disney`。截圖 `AE=0` |
| 3 錯誤注入 `test-hls cenc 30` quota | PASS | 結束碼 1。t=0.014 顯示訊息。截圖 `AE=0` |
| 3 不存在的種類 `disney:bogus` | PASS | `unknown kind "bogus" (quota, region, auth); not used`。`test-play 10`：`frames: shown=241 dropped=0`，結束碼 0 |
| 4 privacy mode：`test-hls cbcs 15` | PASS | 結束碼 0，之後暫時目錄有 1 個 `common`。`frames: shown=361 dropped=0`，`decode_errors=0` |
| 4 privacy mode：同一個目錄 `test-play 30` | PASS | 結束碼 0。session 建立 1 次。`service certificate 714 bytes to the same session (privacy mode)`。`no key` 0 行。`frames: shown=721 dropped=0`，`decode_errors=0` |
| 4 privacy mode：同一個目錄 `test-hls cenc 30` | PASS | 結束碼 0。session 建立 1 次。privacy mode 的 log 同上。`no key` 0 行。`frames: shown=747 dropped=5 (0.66%)`，`decode_errors=0`。單獨重跑 1 次：`shown=747 dropped=4 (0.53%)`，load 32.03。見說明 |
| 5 REQ-MSV-061 | PASS | 本次所有 log 搜尋 `eyJ`、`Bearer <字>`、`hmac=`、`psid=`、`aid=`、`did=`：0 個檔 |
| 6 REQ-MSV-064 | PASS | rc 的 `cargo test --release --locked`（platform，`docs/releases/v0.4.0-rc.1.log`，`526e24b`）：lib 587 passed，0 failed，4 ignored。omniplay bin 19 passed。rc 沒有跑 clippy，clippy 以合併時 platform 的結果為準（`playback_url_requests`） |
| 7 regress | PASS | qa-2 的 rc regress：`summary pass=16 diff=0`，`load_max=35.45 lowload=1`（`--max 99 --hold 1`，`--base` 是 platform 的 m187 結果） |
| 8 測試數量、clippy | PASS | rc 的 `cargo test --release --locked`（platform，`docs/releases/v0.4.0-rc.1.log`，`526e24b`）：lib 587 passed，0 failed，4 ignored。omniplay bin 19 passed。rc 沒有跑 clippy，clippy 以合併時 platform 的結果為準 |
| `play not-a-title` | PASS | 結束碼 2。錯誤 1 行，列出 Netflix 與 Disney+ 的格式 |
| `--help` 的 `login` 行 | PASS | `log in (services: netflix, disney; disney --from-browser: paste the web refresh token)`。`--from-browser` 是 D1-LOGIN-BROWSER 加的 |

說明：

- `test-hls cenc 30` 有 4～5 張掉格。qa 在 main 驗收時是 `dropped=0`。本次 load 約 32～37。本項的驗收是 privacy mode（session 數、`no key`、`decode_errors`），不含掉格數。DEF-DSN-MULTIMOOF 一節的 `test-hls cenc 60` 是 `dropped=0`。
- rc 沒有 `nfpoc test-license`（TD-ONEBIN-TOOLS）。privacy mode 的暫時目錄由 `test-hls cbcs 15` 開始。

### 沒有重測的項目

- Disney+ 真實帳號的播放網址、license、release、進度回報、真實錯誤碼：要 Disney+ 帳號與租約。
- `play <Disney+ id>`：會對服務送請求。

### 帳號實測

- **租約：** 第 2 段 `RC-v0.4.0-seg2`。Netflix 主租約到 01:49:06 歸還。Disney+ 主租約 01:27:12～02:31:03。
- **執行檔：** `omniplay-rc`（sha256 開頭 `7948add908d8798e`），經主 tree 的 `tools/headless.sh`。
- **其他程序：** 使用者的 `omniplay-dev browse`（PID 22373）全程執行中。照決定 107 第 6 項，不算佔用，沒有停止它。
- **記錄：** log 寫檔前過濾。片名、設定檔名稱、帳號資料只留在 qa 的 scratchpad。截圖寫完報告後刪除。
- **判定：** PASS。進度回報回 HTTP 400，記在 DEF-DSN-PROGRESS。

| 播放 | 來源 | map 數 | discontinuity | 結果 |
|---|---|---|---|---|
| b（01:34） | 首頁（同時做 M5） | 2 | 1 | `start` 後播放，`license released` |
| d（01:54） | 搜尋結果 | 4 | 3 | `start_ms=2195`，`license released` |
| e（01:45） | Netflix 後立刻播 | 1 | 0 | `start_ms=1726`，`license released`，`release_ms=5` |
| DSN-SYNC-1 第 2 次 | `play`（deeplink） | 5 | 4 | 303.07 秒，`shown=7254 dropped=0 avg_fps=23.93`，`cdm: nonmono=0 decode_errors=0` |
| DSN-SYNC-1 第 3 次 | `play`（deeplink） | 5 | 4 | 66.78 秒，`shown=1574 dropped=1 avg_fps=23.56` |

- 每次都有 1 行 `[disney] license 674 bytes`。播放網址、license、release 的錯誤行：0 行。
- 真實的錯誤碼：這次沒有遇到播放錯誤，所以沒有驗證錯誤碼的顯示。
