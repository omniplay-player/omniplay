# qa 報告：TD-DSN-PLAY-NITS

- **Issue：** issue #189（合併 commit `3a6314d`）
- **版本：** 改前 `154073a`，改後 `3a6314d`。2 版都用 `git archive` 取出再 build。不是 rc。
- **日期：** 2026-12-16
- **執行環境：** 每次用新的暫時 `HOME` 與 `XDG_*`。開視窗的指令都加主 tree 的 `tools/headless.sh`。只用 `browse --fake`（Disney+ 分區播 Axinom cbcs）。沒有送 Disney+ 或 Netflix 的請求。
- **結論：** PASS。

## 結果

| 驗收 | 結果 | 證據 |
|---|---|---|
| 1 HTTP 429 | PASS | `disney_play::tests::http_429_is_unavailable_and_keeps_the_login`、`disney_auth::tests::switch_profile_429_keeps_the_login`、`refresh_unavailable_keeps_the_login` ok。其他登入失效的測試（`refresh_error_is_login_expired`、`missing_file_is_login_expired` 等）ok |
| 2 按 `Esc` 到結束播放 | PASS | 結束事件延遲 3 秒（`NFVIEW_FAKE_PROGRESS_DELAY_MS=3000`）：改後 0.007 秒與 0.014 秒。不延遲：改後 0.192 秒與 0.007 秒，改前 0.007 秒與 0.007 秒。都不到 0.5 秒 |
| 2 log | PASS | 改後延遲 3 秒時：`play end ... via=Esc license released` 先出現，之後才有 `progress playbackEnded sent` 與 `waited 2501 ms for the last events`。第 2 次播放前，程式等上一次的結束事件送出 |
| 3 regress | PASS | 改後 `--base <改前的結果>`：`summary pass=16 diff=0` |
| 3 `browse --fake` | PASS | 不延遲時，改前與改後各 2 次播放：行數 129 對 128。差異只有時間與 1 行分段下載（播放時間長短） |
| 4 `cargo test` | PASS | 改前 489 passed，改後 493 passed，0 failed。clippy 依 platform 的結果 |
| token | PASS | qa 的 log：`rg 'eyJ\|Bearer [A-Za-z0-9]'` 0 個檔案 |

- regress 經 `tools/lowload.sh --max 99 --hold 1`，`load_max` 16.37 與 14.41。本機有不屬於本專案的負載，依決定 79 採用。

## 說明

- 改前的版本沒有 `NFVIEW_FAKE_PROGRESS_DELAY_MS`，也不送測試內容的進度事件。所以「改前延遲 3 秒」的數字和不延遲相同，進度事件的順序沒有改前的 log 可比。
- 真實帳號的 Disney+ 進度事件：併到 DSN-ACCT-1 的 D1-PLAY 實測。

## 原始資料

- scratchpad 的 `nits.sh`、`nits.log`、`nits/`。

## v0.4.0-rc.1 重測

- **版本：** v0.4.0-rc.1（`526e24b`）
- **執行檔：** `~/.local/bin/omniplay-rc`（`/home/foxdie/.local/opt/omniplay/v0.4.0-rc.1/omniplay`，sha256 開頭 `7948add908d8798e`）
- **判定：** PASS（不用帳號的範圍）。帳號實測的判定見本節末的「帳號實測」
- **日期：** 2026-12-17 00:45～00:47
- **執行環境：** 每次用新的暫時 `HOME` 與 `XDG_*`，設 `OMNIPLAY_NO_AUDIO=1`。開視窗的指令加主 tree 的 `tools/headless.sh`。fixture 取自 `526e24b`，和 qa 相同拿掉 `profiles.json`。Disney+ 分區播 Axinom cbcs。load 16.77～24.39。沒有送 Disney+ 或 Netflix 的請求。

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| 1 HTTP 429 | PASS | rc 的 `cargo test --release --locked`（platform，`docs/releases/v0.4.0-rc.1.log`，`526e24b`）：lib 587 passed，0 failed，4 ignored。omniplay bin 19 passed。rc 沒有跑 clippy，clippy 以合併時 platform 的結果為準 |
| 2 按 `Esc` 到結束播放（結束事件延遲 3 秒） | PASS | 2 次播放：0.016 秒、0.021 秒。都不到 0.5 秒 |
| 2 按 `Esc` 到結束播放（不延遲） | PASS | 2 次播放：0.164 秒、0.015 秒。都不到 0.5 秒 |
| 2 log | PASS | 延遲 3 秒時：`play end ... via=Esc license released` 先出現，之後才有 `progress playbackEnded sent` 與 `waited 2504 ms for the last events`。第 2 次播放在上一次的結束事件送出後才開始 |
| 3 `browse --fake` | PASS | 2 個條件都是結束碼 0。和 qa 的 `3a6314d` log 比較（正規化後）：不延遲 128 對 143 行，延遲 3 秒 129 對 145 行。多的行只有之後加的功能：`services enabled=`、`catalog_cache`、HLS 的 `map 1/1` 與 `moofs=1` |
| 3 regress | PASS | qa-2 的 rc regress：`summary pass=16 diff=0`，`load_max=35.45 lowload=1`（`--max 99 --hold 1`，`--base` 是 platform 的 m187 結果） |
| 4 `cargo test`、clippy | PASS | rc 的 `cargo test --release --locked`（platform，`docs/releases/v0.4.0-rc.1.log`，`526e24b`）：lib 587 passed，0 failed，4 ignored。omniplay bin 19 passed。rc 沒有跑 clippy，clippy 以合併時 platform 的結果為準 |
| token | PASS | 本次所有 log 搜尋 `eyJ`、`Bearer <字>`、`hmac=`、`psid=`、`aid=`、`did=`：0 個檔 |

### 沒有重測的項目

- 真實帳號的 Disney+ 進度事件：要 Disney+ 帳號與租約。

### 帳號實測

- **租約：** 第 2 段 `RC-v0.4.0-seg2`。Netflix 主租約到 01:49:06 歸還。Disney+ 主租約 01:27:12～02:31:03。
- **執行檔：** `omniplay-rc`（sha256 開頭 `7948add908d8798e`），經主 tree 的 `tools/headless.sh`。
- **其他程序：** 使用者的 `omniplay-dev browse`（PID 22373）全程執行中。照決定 107 第 6 項，不算佔用，沒有停止它。
- **記錄：** log 寫檔前過濾。片名、設定檔名稱、帳號資料只留在 qa 的 scratchpad。截圖寫完報告後刪除。
- **判定：** PASS（播放的部分）。進度回報本身回 HTTP 400，記在 DEF-DSN-PROGRESS（FAIL）。

| 項目 | 判定 | 證據 |
|---|---|---|
| 真實的進度事件 | — | 每個事件都回 `HTTP 400, error code invalid-payload`。見 `docs/qa/DEF-DSN-PROGRESS.md` 的帳號實測 |
| 事件的順序 | PASS | DSN-SYNC-1 第 2 次：`playbackStarted` 1、`playbackHeartbeat` 4（log 減量後）、`playbackEnded` 1。第 3 次：1、2、1 |
| 失敗時播放不停止 | PASS | 5 次 Disney+ 播放都到按鍵結束，`license released`，「已停止播放」0 行 |
