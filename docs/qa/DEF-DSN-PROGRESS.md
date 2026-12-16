# qa 報告：DEF-DSN-PROGRESS

- **Issue／PR：** issue #227，PR #231（合併 commit `bbe4daf`）
- **版本：** qa 用 `git archive 62ad90a` 自己 build 的 `omniplay`（含 `bbe4daf`）。sha256 開頭 `776cd3c23a4a6967`。`bbe4daf` 之後只多 DEF-DSN-MULTIMOOF，不改進度回報。
- **日期：** 2026-12-16（18:54～19:12）
- **判定：** PASS（不用帳號的範圍）。真實帳號的進度回報還沒做，等 DSN-ACCT-1 的播放。

## 測試條件

- 只用 `--fake` 與假的 HTTP 回應（`cargo test`）。沒有送 Netflix 或 Disney+ 的請求。
- 每次用新的暫時 `HOME` 與 `XDG_*`。開視窗的指令都加主 tree 的 `tools/headless.sh`。

## 結果

| 驗收 | 操作 | 結果 |
|---|---|---|
| 3：`cargo test` | `cargo test --release --locked` | exit 0。lib 564 passed、4 ignored、0 failed。`omniplay` 執行檔 19 passed |
| 1：進度回報的測試 | 同上 | `progress_url_condition_is_fresh`、`progress_url_without_condition_unchanged`、`progress_http_errors_log_only`、`progress_network_error_kind_only`、`progress_repeated_failures_thinned`、`progress_failures_do_not_stop_reports`、`progress_start_pause_heartbeat_end_same_id`、`progress_without_start_sends_nothing` 都是 ok |
| `--fake` 的 Disney+ 播放 | 選片畫面選 Disney+ 的片子播放，再按 `Esc`，base（`c77e354`）與新版 | 2 版都 exit 0，`license released` 1 次，「已停止播放」0 行。新版和 base 只差 M6 的 1 行、DEF-DSN-MULTIMOOF 的 4 行 `moofs=` 與數字 |
| 2：REQ-MSV-061 | 用 REQ-MSV-061 的 2 個搜尋式搜尋 2 個 log | 0 筆 |

## 說明

- `--fake` 不送進度回報，log 沒有 `[disney] progress` 的行。log 中的 `progress` 是選片畫面「繼續觀看」的進度條，和本任務無關。HTTP 400、401、503 與網路錯誤的處理，只能用 `cargo test` 驗證。

## 沒有驗證的項目

- 真實帳號的進度回報：伺服器仍可能回 400。要確認 log 寫 `not sent (HTTP 400); playback continues`，播放不停止，沒有「已停止播放」。lead 決定併進 DSN-ACCT-1 的 REQ-MSV-021（Disney+ 播 5 分鐘）與 DSN-SYNC-1 第 2、3 次，結果補進本報告。
- clippy、regress：qa 沒有重跑，以 platform 的結果為準（`docs/test-reports/DEF-DSN-PROGRESS.md`）。

## v0.4.0-rc.1 重測

- **版本：** v0.4.0-rc.1（`526e24b`）
- **執行檔：** `~/.local/bin/omniplay-rc`（`/home/foxdie/.local/opt/omniplay/v0.4.0-rc.1/omniplay`，sha256 開頭 `7948add908d8798e`）
- **判定：** FAIL。不用帳號的範圍是 PASS。帳號實測的進度回報回 HTTP 400，見本節末的「帳號實測」
- **日期：** 2026-12-17 00:37～00:38
- **執行環境：** 暫時的 `HOME` 與 `XDG_*`，設 `OMNIPLAY_NO_AUDIO=1`。`services.json` 預先選好設定檔（和 qa 相同）。開視窗的指令加主 tree 的 `tools/headless.sh`。fixture 取自 `526e24b`。load 29.87。沒有送 Netflix 或 Disney+ 的請求。

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| 1 進度回報的測試、3 `cargo test` | PASS | rc 的 `cargo test --release --locked`（platform，`docs/releases/v0.4.0-rc.1.log`，`526e24b`）：lib 587 passed，0 failed，4 ignored。omniplay bin 19 passed。rc 沒有跑 clippy，clippy 以合併時 platform 的結果為準 |
| `--fake` 的 Disney+ 播放，再按 `Esc` | PASS | 結束碼 0。160 行（qa 的 `62ad90a` 也是 160 行）。`license released` 1 次，「已停止播放」0 行，`[disney] progress` 0 行。去掉數字後和 qa 的 log 比較：只差 fixture 的路徑 1 行 |
| 2 REQ-MSV-061 | PASS | 本次的 log 搜尋 `eyJ`、`Bearer <字>`、`hmac=`、`psid=`、`aid=`、`did=`：0 個檔 |
| clippy、regress | PASS | qa-2 的 rc regress：`summary pass=16 diff=0`，`load_max=35.45 lowload=1`（`--max 99 --hold 1`，`--base` 是 platform 的 m187 結果） |

### 沒有重測的項目

- 真實帳號的進度回報（HTTP 400 時播放不停止）：要 Disney+ 帳號與租約。

### 帳號實測

- **租約：** 第 2 段 `RC-v0.4.0-seg2`。Netflix 主租約到 01:49:06 歸還。Disney+ 主租約 01:27:12～02:31:03。
- **執行檔：** `omniplay-rc`（sha256 開頭 `7948add908d8798e`），經主 tree 的 `tools/headless.sh`。
- **其他程序：** 使用者的 `omniplay-dev browse`（PID 22373）全程執行中。照決定 107 第 6 項，不算佔用，沒有停止它。
- **記錄：** log 寫檔前過濾。片名、設定檔名稱、帳號資料只留在 qa 的 scratchpad。截圖寫完報告後刪除。
- **判定：** FAIL。真實帳號的進度回報每次都回 HTTP 400。播放沒有中斷，log 的處理符合驗收 1。

| 項目 | 判定 | 證據 |
|---|---|---|
| 進度回報送出 | FAIL | 5 次 Disney+ 播放（b、d、e、DSN-SYNC-1 第 2、3 次），每個事件都是 `progress: HTTP 400, error code invalid-payload`。`playbackStarted`、`playbackHeartbeat`、`playbackEnded` 都是 `not sent (HTTP 400); playback continues` |
| HTTP 400 時播放不停止 | PASS | 5 次都播到按鍵結束，`license released`。DSN-SYNC-1 第 2 次播 303.07 秒：`frames: shown=7254 dropped=0`，`playbackHeartbeat` 失敗 4 行，「已停止播放」0 行 |
| 連續失敗的 log 減量 | PASS | 第 2 次的 heartbeat：`(10 failures since the last sent event)`，沒有每次都寫 1 行 |
| 結束時等最後的事件 | PASS | `progress: waited 200 ms for the last events`（b）、`waited 0 ms`（d、e） |
| REQ-MSV-061 | PASS | 5 個 log 搜尋 `eyJ`、`Bearer`、`hmac=`、`psid=`、`aid=`、`did=`：0 筆 |

過濾後的 log 行（e）：

```
[disney] progress: HTTP 400, error code invalid-payload
[disney] progress playbackStarted not sent (HTTP 400); playback continues
[disney] progress: HTTP 400, error code invalid-payload
[disney] progress playbackEnded not sent (HTTP 400); playback continues
[disney] progress: waited 0 ms for the last events
```

### omniplay 送出的 payload 欄位

- 來源：`526e24b` 的 `src/disney_play.rs` `event_body`。log 不寫 payload，所以欄位名稱取自原始碼。
- 方法：`POST`，網址是 SDK 設定的 `progress` 端點。

| 欄位 | 型別 |
|---|---|
| `events` | 陣列，1 個物件 |
| `events[].eventType` | 字串（`playbackStarted`、`playbackHeartbeat`、`playbackEnded` 等） |
| `events[].playbackSessionId` | 字串 |
| `events[].contentId` | 字串 |
| `events[].playheadPositionMs` | 數字 |
| `events[].timestamp` | 數字（Unix 毫秒） |

- 原始碼的註解寫這些欄位名稱是 **[不確定]**（研究 T10）。

### 網頁版比較（f）：未取得

- 第 1 次（02:15:47～02:18:01）：腳本開 `/play/<id>`，網頁版轉回首頁。每個時間點都找不到 `<video>`，沒有播放。自我掃描命中，輸出檔已刪除。
- 第 2 次（02:23:12～02:23:46）：30 秒內沒有開始播放（路徑 `/zh-hant/home`，`<video>` 0 個）。停止，沒有寫檔。
- 第 3 次（02:29:03～02:29:37）：網址改成 `/zh-hant/play/<uuid>`，仍轉回首頁。停止，沒有寫檔。
- lead 決定不再補跑。網頁版的 payload 怎麼取得，由 triage 決定（`wt/lead-build/qa-rc040-webprog-hit-reply.md`）。
- 結論：網頁版的欄位比較記「未取得」。HTTP 400 的根因交 triage。
