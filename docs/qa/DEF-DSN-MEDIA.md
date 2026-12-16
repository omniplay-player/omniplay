# qa 報告：DEF-DSN-MEDIA（Disney+ mediaPayload 回 500）

- **Issue／PR：** #188（PR #192，合併 commit `2ba4543`）
- **版本：** qa 用 `git archive 2ba4543` 自己 build 的 `omniplay`。比較用的 base 是 qa 同一天 DEF-DSN-DEEPLINK（`cfcd4df`）的結果。
- **日期：** 2026-12-16（執行時間 16:41:46 到 17:01:29）
- **判定：** PASS（`cargo test` 與 `--fake` 的範圍。真實帳號只有 `play` 指令的間接證據）

## 測試條件

- 只用 `--fake tests/fixtures/browse`（取自 `2ba4543`）、Sintel 與 Axinom 的公開測試內容。本次沒有送 Netflix 或 Disney+ 的請求。沒有碰真實的 `~/.config/omniplay/`。
- 每組測試用新的暫時 `HOME`、`XDG_CONFIG_HOME`、`XDG_CACHE_HOME`、`XDG_DATA_HOME`，並設 `OMNIPLAY_NO_AUDIO=1`。
- 視窗都經主 tree 的 `tools/headless.sh` 開啟。操作只用 `NFVIEW_UI_SCRIPT` 的按鍵。
- regress 經 `tools/lowload.sh --max 99 --hold 1`（決定 79）。
- `--fake` 的 Disney+ opener 不送 `mediaPayload`。本文與 header 只用 `cargo test`（假的 HTTP 回應）與原始碼搜尋驗證。

## 結果

| 項目 | 操作 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins` | exit 0 |
| 條件 4：`cargo test` | `cargo test --release --locked` | exit 0。lib 428 passed、2 ignored、0 failed（DEF-DSN-DEEPLINK 是 422）。`omniplay` 執行檔 17 passed |
| 條件 1：報告第 6 節的 6 個案例 | `cargo test` | `media_request_shape`、`media_request_no_old_fields_no_more_than_chrome`、`media_request_headers`、`request_id_is_new_for_each_request`、`playback_url_requests`、`license_request_and_errors` 都 ok |
| 條件 2：`X-Request-Yp-Id` | `cargo test` | `yp_id_login_and_after_login`、`request_headers_chrome_linux`、`request_id_headers` 都 ok |
| 條件 3：其他任務的測試 | `cargo test` | `disney_play` 20 個、`disney_catalog` 18 個 ok。`disney_auth` 30 個 ok、1 個 ignored（`live_register_device`）。M3 的 `disney_opener_*` 3 個與 `disney_open` 2 個 ok |
| debug log | `cargo test` | `media_debug_line_names_only` ok。測試的期望值只有狀態、錯誤碼、欄位名稱 |
| 本文（原始碼） | `git grep` `src/disney_play.rs` | `"assetInsertionStrategies": {"point": "SGAI", "range": "SGAI"}`。`codecs` 只有 `h.264` 與 `aac`（`muxed: false`）。`assetInsertionStrategy`、`videoRanges`、`audioTypes`、`supportsMultiCodecMaster`、`frameRates`、`adTracking`、`targeting` 只出現在說明與否定的測試 |
| 決定 56 | 同上 | 測試檢查本文沒有 `h.265`、`hevc`、`eac3`、`atmos`、`hdr10`、`dolby_vision`、`1920x1080`、`3840x2160`、`"h264"` |
| header 函式 | `git grep 'fn (request_)?headers'` | 共用的是 `disney_auth::request_headers`。`disney_play` 呼叫它。`disney_catalog::headers` 也只呼叫它，用 `YP_SERVICE_ID_HOME` |
| `X-Disney-PlaybackId` | `git grep` | 只在 `mediaPayload` 加上（`src/disney_play.rs:556`）。測試確認其他請求沒有 |
| 條件 3：`browse --fake` | M3 的只用按鍵腳本（Netflix 20 秒、`Esc`、Disney+ 20 秒、`Esc`、`Q`） | exit 0。`license released` 2 次（`release_ms=9`、`release_ms=5`），2 次都回到詳細頁。Disney+：`frames: shown=532 dropped=0`，`cdm: nonmono=0 decode_errors=0` |
| 和 DEF-DSN-DEEPLINK 的 log 比較 | 去掉時間與暫時路徑後排序比較 | 行數 275 對 275。差異只有 ms 數值（例如 `seek first frame ... after 1221 ms` 對 `1157 ms`） |
| Disney+ 詳細頁播放 | 開 Disney+ 第 1 部（`kind=movie`），按播放，`Esc` | exit 0。`license released`，`release_ms=5`，回到詳細頁 |
| regress | `tools/regress.sh --base <DEF-DSN-DEEPLINK 的結果>` | `summary pass=16 diff=0`，exit 0。`load_max=13.44` |
| 文件 | `sttc_lint.mjs docs/usage.md` | `0 finding(s)` |
| log 搜尋 | 用 `rg -l` 搜尋所有 log 的 JWT 字首與 bearer token | 0 個檔案 |

## 說明

- 真實帳號的間接證據：`docs/qa/DEF-DSN-MULTIMAP.md`（2026-12-16）。執行檔是 `c451297`，包含 `2ba4543`。
- 那次用 `play` 播 Disney+ 1 集的 `/play/<UUID>` 網址。log 沒有 `mediaPayload` 的錯誤。之後讀到播放清單（`master: 6 variants`），license 674 bytes。結束時有 `license released`，`release_ms=835`。
- 讀到播放清單代表 `mediaPayload` 回了串流網址。所以本任務的 500 在那次沒有出現。
- regress 時本機負載高（`load_max=13.44`）。所有項目都通過門檻，依決定 79 採用。

## 沒有驗證的項目

- clippy：qa 沒有重跑。以 platform 的結果為準：exit 0（`docs/test-reports/DEF-DSN-MEDIA.md`）。
- 真實請求的 header 與本文：qa 沒有看實際送出的內容。只用 `cargo test` 與原始碼驗證。
- `OMNIPLAY_DISNEY_DEBUG=1` 的實際輸出：沒有實測。
- 選片畫面播放真實的 Disney+：沒有實測。真實播放只有 `play` 指令 1 次（DEF-DSN-MULTIMAP）。

## v0.4.0-rc.1 重測

- **版本：** v0.4.0-rc.1（`526e24b`）
- **執行檔：** `~/.local/bin/omniplay-rc`（`/home/foxdie/.local/opt/omniplay/v0.4.0-rc.1/omniplay`，sha256 開頭 `7948add908d8798e`）
- **判定：** PASS（不用帳號的範圍）
- **日期：** 2026-12-17 00:35～00:37
- **執行環境：** 每組用新的暫時 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME`。設 `OMNIPLAY_NO_AUDIO=1`。視窗經主 tree 的 `tools/headless.sh`，操作只用 `NFVIEW_UI_SCRIPT` 的按鍵。假資料是 `526e24b` 的 `tests/fixtures/browse`。負載（`/proc/loadavg` 1 分鐘值）32.91～35.33。沒有送 Netflix 或 Disney+ 的請求。
- **按鍵腳本的調整：** 和 DEF-DSN-DEEPLINK 的 rc 一節相同（P2 的設定檔選單多按 1 次 Enter）。2 個 run 和 DEF-DSN-DEEPLINK 共用。

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| 條件 1～4：`cargo test` | PASS | rc 的 `cargo test --release --locked`（platform，`docs/releases/v0.4.0-rc.1.log`，`526e24b`）：lib 587 passed，0 failed，4 ignored。omniplay bin 19 passed。rc 沒有跑 clippy，clippy 以合併時 platform 的結果為準 |
| 本文（原始碼） | PASS | `src/disney_play.rs:615` `"assetInsertionStrategies": {"point": "SGAI", "range": "SGAI"}`。`:619` `codecs` 只有 `h.264` 與 `aac`（`muxed: false`） |
| 決定 56 | PASS | `h.265`、`hevc`、`eac3`、`atmos`、`hdr10`、`dolby_vision`、`1920x1080`、`3840x2160`、`"h264"` 只出現在說明（606 行）與測試（1583、1597 行，`mod tests` 從 981 行開始） |
| header 函式 | PASS | 共用的是 `disney_auth::request_headers`（`src/disney_auth.rs:680`）。`disney_catalog::headers`（737 行）另外存在，和原報告相同 |
| `X-Disney-PlaybackId` | PASS | 只在 `src/disney_play.rs:633` 加上（`mediaPayload`）。其他 5 行是說明與測試，測試確認其他請求沒有 |
| 2 個服務播放 | PASS | 結束碼 0。`license released` 2 次（`release_ms=30`、`release_ms=9`），2 次都回到詳細頁。Disney+：`frames: shown=520 dropped=0`，`cdm: nonmono=0 decode_errors=0` |
| 和 `2ba4543` 的 log 比較 | PASS | qa 的 `mm/two.log`（`2ba4543`）對 rc：行數 275 對 294。差異只有後來的任務加的行（P2 設定檔選單、M5 `catalog_cache`、M6 `services enabled`、DEF-DSN-MULTIMAP 與 DEF-DSN-MULTIMOOF 的 HLS 行）與 ms 數值 |
| Disney+ 詳細頁播放 | PASS | 開 Disney+ 第 1 部（`kind=movie`），按播放，`Esc`。結束碼 0。`license released`，`release_ms=15`，回到詳細頁 |
| regress | PASS | qa-2 的 rc regress：`summary pass=16 diff=0`，`load_max=35.45 lowload=1`（`--max 99 --hold 1`，`--base` 是 platform 的 m187 結果） |
| 文件 | PASS | `526e24b` 的 `docs/usage.md`：`sttc_lint.mjs` `0 finding(s)` |
| log 搜尋 | PASS | 所有 log 的 JWT 字首與 bearer token：0 個檔案 |

### 沒有重測的項目

- 真實請求的 header 與本文、`OMNIPLAY_DISNEY_DEBUG=1` 的實際輸出、選片畫面播放真實的 Disney+：要用 Disney+ 帳號。原報告也沒有實測。本任務不在 qa 的帳號清單，由 qa-2 轉給 qa 判斷。

### 原始資料

- 記錄：qa-2 scratchpad 的 `B1/browse2/two.log`、`ep.log`、`B1/docs.txt`。
- 腳本：`B1/browse2.sh`。

### 帳號實測（qa，第 2 段）

- **租約與執行檔：** 第 2 段 `RC-v0.4.0-seg2`。`omniplay-rc`（sha256 開頭 `7948add908d8798e`），經主 tree 的 `tools/headless.sh`。使用者的 `omniplay-dev browse`（PID 22373）執行中，照決定 107 第 6 項不算佔用。
- **判定：** PASS（log 的間接證據）
- Disney+ 播放 5 次（b、d、e、DSN-SYNC-1 第 2、3 次）都取得播放網址與 license（`[disney] license 674 bytes`），都有 `license released`。
- `mediaPayload` 的錯誤行：0 行。log 不寫 `mediaPayload` 的內容，所以只有間接證據。
