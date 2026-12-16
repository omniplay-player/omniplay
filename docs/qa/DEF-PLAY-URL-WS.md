# qa 報告：DEF-PLAY-URL-WS

- **Issue／PR：** issue #163，PR #168（合併 commit `1bc528d`）
- **版本：** `1bc528d`，用 `git archive` 取出後 build。只改 `src/bin/omniplay/commands/play.rs`。不是 rc。
- **日期：** 2026-12-16
- **執行環境：** 用新的暫時 `HOME` 與 `XDG_*`。只執行程式會拒絕的 `play` 參數，所以沒有播放，沒有送出請求，也不需要租約。指令加主 tree 的 `tools/headless.sh` 字首。
- **結論：** PASS（驗收 1～3）。

## 結果

| 條件 | 結果 | 證據 |
|---|---|---|
| 1 測試案例 | PASS | `cleaned_like_url_crate` 有 issue 列出的全部參數：開頭空白、開頭 tab、中間換行、`https://user:pw@[bad`。每個都檢查「拒絕，而且錯誤訊息不含 `user`、`pw`、換行」。`"  https://www.netflix.com/watch/123  "` 判定成 `Target::Netflix(123)`。另外多 3 個案例：`" https:\\user:pw@..."`、`"https:user:pw@..."`、夾 tab、CR、LF 與控制字元的 Netflix 網址 |
| 2 測試全過 | PASS | `cargo test --release --locked`：lib 395 passed、0 failed、2 ignored。`omniplay` 執行檔 10 passed（改前 9）。`commands::play::tests` 8 個都 ok，含 DEF-PLAY-URL 的既有測試 `error_without_userinfo`、`error_without_query_and_fragment`、`netflix_targets`、`disney_targets`、`unknown_targets`。clippy 以 platform 的報告為準（exit 0），qa 沒有執行 |
| 3 實際執行 | PASS | qa 另外用執行檔試 6 個參數，見下表。每個都 exit 2，stderr 2 行，`user`、`pw`、`q=1`、`#f` 都是 0 筆，沒有 license 的行 |

qa 用執行檔試的參數（`omniplay play <參數>`）：

| 參數 | 錯誤訊息中的參數 |
|---|---|
| `" https://user:pw@evil.com/x"` | `https://<redacted>@evil.com/x` |
| 開頭 tab | `https://<redacted>@evil.com/x` |
| `user` 中間換行 | `https://<redacted>@evil.com/x` |
| `"https://user:pw@[bad"` | `https://<redacted>@[bad` |
| 前後空白，加 `?q=1#f` | `https://<redacted>@evil.com/x`（不印 query 與 fragment） |
| `"https://user@evil.com/watch/1"`（沒有密碼） | `https://<redacted>@evil.com/watch/1` |

## 說明

- regress：本任務只改 `play` 的參數處理。qa 用 platform 的結果，沒有重跑。結果是 `summary pass=16 diff=0`（`load_max=4.54`、`lowload=0`），依決定 79 採用。

## 沒有驗證的項目

- 前後有空白的 Netflix 網址實際播放：要 Netflix 租約。判定結果以 `cargo test`（`Target::Netflix(123)`）為準。

## 原始資料

- scratchpad 的 `ws.sh`、`ws.log`、`ws/`（`test.log` 與每個參數的輸出）。

## v0.4.0-rc.1 重測

- **版本：** v0.4.0-rc.1（`526e24b`）
- **執行檔：** `~/.local/bin/omniplay-rc`（`/home/foxdie/.local/opt/omniplay/v0.4.0-rc.1/omniplay`，sha256 開頭 `7948add908d8798e`）
- **判定：** PASS（不用帳號的範圍）
- **日期：** 2026-12-17 00:36
- **執行環境：** 每次都用新的暫時 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME`，`OMNIPLAY_NO_AUDIO=1`。指令加主 tree 的 `tools/headless.sh` 字首，再用 `bwrap --unshare-net` 切斷網路。只執行程式會拒絕的參數，沒有播放。load 約 36（`/proc/loadavg` 36.31）。

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| 1 測試案例 | PASS | rc 的 `cargo test --release --locked`（platform，`docs/releases/v0.4.0-rc.1.log`，`526e24b`）：lib 587 passed，0 failed，4 ignored。omniplay bin 19 passed。rc 沒有跑 clippy，clippy 以合併時 platform 的結果為準 |
| 2 測試全過 | PASS | rc 的 `cargo test --release --locked`（platform，`docs/releases/v0.4.0-rc.1.log`，`526e24b`）：lib 587 passed，0 failed，4 ignored。omniplay bin 19 passed。rc 沒有跑 clippy，clippy 以合併時 platform 的結果為準 |
| 3 實際執行 | PASS | 6 個參數都是結束碼 2，stdout 0 位元組，stderr 2 行。`user`、`pw@`、`q=1`、`#f` 都是 0 筆。license 的行 0 筆。結果見下表 |
| 回歸 | PASS | qa-2 的 rc regress：`summary pass=16 diff=0`，`load_max=35.45 lowload=1`（`--max 99 --hold 1`，`--base` 是 platform 的 m187 結果） |

| 參數 | 錯誤訊息中的參數 |
|---|---|
| `" https://user:pw@evil.com/x"` | `https://<redacted>@evil.com/x` |
| 開頭 tab | `https://<redacted>@evil.com/x` |
| `user` 中間換行 | `https://<redacted>@evil.com/x` |
| `"https://user:pw@[bad"` | `https://<redacted>@[bad` |
| 前後空白，加 `?q=1#f` | `https://<redacted>@evil.com/x`（不印 query 與 fragment） |
| `"https://user@evil.com/watch/1"`（沒有密碼） | `https://<redacted>@evil.com/watch/1` |

- 6 個結果和 main 驗收時相同。
- `git diff 1bc528d 526e24b -- src/bin/omniplay/commands/play.rs` 是 152 行，有 4 個 commit（M3、DEF-DSN-DEEPLINK 2 個、TD-DSN-PLAY-NITS）。都是 Disney+ 的播放路徑，不改參數處理的結果。

### 沒有重測的項目

- 前後有空白的 Netflix 網址實際播放：要 Netflix 租約。main 驗收時也沒有執行，以 `cargo test`（`Target::Netflix(123)`）為準。

原始資料：scratchpad 的 `D1/func.sh`、`D1/func.log`、`D1/func/uw*.err`（本機，沒有 commit）。
