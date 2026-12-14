# DEF-CDM-PRIVACY：測試內容 `CDM Decrypt status 2 (2 = no key)`，錯誤畫面收到 SIGINT 不結束

triage，2026-12-15。依據：lead 的 `tnokey.md` 與 issue #127 最後一則留言。

## 結論

1. **no key 的根因（已重現）：** 02:42 左右，swe-82 用真實的 CDM 資料目錄跑了 Axinom 的 cbcs 測試內容。之後 CDM 在這個目錄留下 1 個檔案 `common`。從此，同一個目錄的每個 CDM session 都進入 privacy mode。第 1 個訊息是 2 bytes 的 service certificate 請求，不是 license 請求。`testcontent::license_for` 把它當成 license 請求送出，收到的是 service certificate（714 bytes），`update` 後沒有金鑰。lead 的推測正確。
2. **觸發的時間點：** 不是 02:35:45 的目錄搬移，也不是暫時的 `HOME`。暫時的 `HOME` 每次都是空目錄，反而正常。
3. **Netflix 路徑不受影響（依程式碼判斷）：** `src/netflix.rs:243`、`:276` 在 `license_challenge` 前先呼叫 `set_server_certificate`，CDM 已有 service certificate，不會送出請求。這是 Chrome 的做法。沒有用 Netflix 實測。
4. **SIGINT 不結束的根因（已重現）：** 和錯誤畫面無關。播放程式的 SIGINT 是「忽略」（`SIG_IGN`），`test-play` 沒有裝 SIGINT handler，所以忽略的狀態一直存在。忽略的狀態從 2 個地方繼承：
   - `tools/headless.sh:79`（e85d283，2026-12-15 05:20）用 `&` 在背景啟動 `timeout`。
   - swe-77 的 `tools/perf/pss_breakdown.sh:56` 也用 `&` 啟動指令。
   非互動的 bash 用 `&` 啟動的程式，SIGINT 與 SIGQUIT 是 `SIG_IGN`。程式正常播完時會自己結束，所以之前沒有人發現。

## 1. no key

### 1.1 log 中的 license 長度

| log | 時間 | license 回應 | 結果 |
|---|---|---|---|
| swe-82 `cenc.log` | 02:41:30 | 1098 bytes | 正常 |
| swe-82 `cbcs.log`（Axinom） | 02:43:31 | 916 bytes | 正常 |
| swe-82 `r1.log`～`r4.log` | 05:19～05:23 | 714 bytes | no key |
| swe-82 修正後 `r8-*.log` | 05:29 | 先 service certificate 709／701 bytes，再 license 1098／916 bytes | 正常 |

Sintel 的 log（`ac2_3.log`、swe-77 `new-play-1.try4.log`）沒有印長度。`ProxyLicense` 不印長度，所以用下面的方法量。

### 1.2 重現

工具：主 tree 的 `target/release/nfpoc test-license`（建置時間 01:20）。它只向 Shaka 的公開 license proxy 取 Sintel 的 license，印出 challenge 與 license 的長度。不開視窗，不出聲音。kid 已遮掉。

| 情況 | CDM 資料目錄 | challenge | license | 金鑰 |
|---|---|---|---|---|
| A | 新的暫時目錄，連跑 3 次 | 1713～1714 bytes | 1228 bytes | 5 個 usable |
| B | 真實目錄（`~/.local/share/omniplay/cdm`），跑 2 次 | **2 bytes** | **714 bytes** | `no usable key` |
| C | 暫時目錄：先 `nfpoc`，再 `test-hls cbcs 15`（Axinom），再 `nfpoc` | 第 1 次 1714 bytes，第 3 次 **2 bytes** | 1228 → **714 bytes** | 第 3 次 `no usable key` |
| D | 接 C，刪掉暫時目錄的 `common` 後再跑 `nfpoc` | 1714 bytes | 1228 bytes | usable |
| E | 接 D：`test-hls cenc 15`（angel-hls），再跑 `nfpoc` | 1714 bytes | 1228 bytes | usable |

- C 的 `test-hls` 用 D1-HLS worktree 的執行檔（05:30），經主 tree 的 `tools/headless.sh`，加 `timeout -s TERM 150`。
- C 之後，暫時目錄出現 `common`。A 與 E 之後，目錄是空的。
- 結論：Axinom 的 cbcs license 讓 CDM 寫出 `common`。只要 `common` 存在，CDM 就進入 privacy mode。Shaka proxy 與 angel-hls 的 license 不會寫出 `common`。

**[不確定]** 我不知道 `common` 的內容，也不知道 Axinom 的 license 中是哪一項讓 CDM 存下這個狀態。我沒有讀這個檔案，也沒有解析 license。

### 1.3 真實目錄的時間

只看檔名與時間，沒有讀內容。

| 項目 | 時間 |
|---|---|
| `~/.local/share/nfplay` 改成 symlink（目錄搬移） | 02:35:45 |
| `~/.local/share/omniplay/cdm/` 目錄最後一次增刪檔案 | **02:42:42** |
| swe-82 `cbcs.log`（Axinom，約 1 分鐘的測試）寫完 | 02:43:31 |
| `common` 的修改時間 | 每次播放都會更新 |
| Chrome 的 `libwidevinecdm.so`（4.10.3112.0） | 2026-10-27 之後沒有變 |

- `cdm/` 目錄在 02:42:42 新增了 `common`，時間落在 swe-82 的 Axinom 測試期間。目前目錄中只有這 1 個檔案。
- 目錄搬移用 `rename`，不改檔案內容，所以不是原因。
- swe-82 的 `test-hls cenc 60`（pid 23332）在 02:45 左右開始，卡了 2 小時 30 分。它是第 1 個失敗的程式。

**說明：** 情況 B 用真實目錄跑了 2 次 `nfpoc test-license`，CDM 因此更新了 `common` 的時間。我沒有讀這個檔案，也沒有複製它。

### 1.4 影響範圍

用 CDM、但沒有先呼叫 `set_server_certificate` 的地方，都會失敗：

| 路徑 | 位置 |
|---|---|
| `test-play`、`test-seek`、`play --fake`、`browse --fake`、`tools/regress.sh` | `ProxyLicense` → `testcontent::license_for`（`src/testcontent.rs:35-40`、`:68-80`） |
| `test-audio`、`test-video` | `testcontent::license` |
| `nfpoc test-license`、`test-decrypt` | `src/bin/nfpoc.rs:24`、`:45` |
| `bench` | `src/bench.rs:56` |
| D1-HLS 的 `HlsLicense` | swe-82 已修正（D1-HLS worktree，還沒 commit） |

- Sintel 前 10 秒左右沒有加密，所以先正常播放，到第 1 個加密分段才失敗。
- `license_for` 在 `update` 後沒有檢查金鑰，所以 license 那一步不報錯。
- Netflix（`NetflixLicense`、`fetch_manifest`、`negotiate`）先設定 Netflix 的 service certificate，不受影響。

## 2. SIGINT 不結束

### 2.1 證據

| 指令 | 播放程式的 `SigIgn` | 說明 |
|---|---|---|
| `bash -c 'rg SigIgn /proc/self/status'` | `0x1000` | 只有 SIGPIPE |
| `tools/headless.sh bash -c 'rg SigIgn /proc/self/status'`，從前景執行 | `0x1006` | 多了 SIGINT（bit 1）、SIGQUIT（bit 2） |
| 非互動 bash 中 `sleep 30 &` | `0x6` | bash 的規則：沒有 job control 時，背景程式忽略 SIGINT、SIGQUIT |
| `bash -c 'env --default-signal=INT,QUIT bash -c "..." & wait'` | `0x1000` | coreutils 9.12 的 `env --default-signal` 可以還原 |

重現：用情況 C 的暫時目錄與 D1-HLS 的執行檔跑 `test-play 120`。指令經 `tools/headless.sh` 加 `timeout -s TERM 150`。外層 script 用 `&` 啟動，和 `pss_breakdown.sh` 相同。

- 播放到第 10 秒左右失敗：`CDM Decrypt status 2 (2 = no key)`。
- 第 25 秒對 `omniplay` 本身送 SIGINT。播放程式 `SigIgn: 0x1006`，`SigCgt` 不含 SIGINT。
- 10 秒後程式仍在執行。送 SIGTERM 後才結束。
- 外層 script 開啟 `set -m`（job control），結果相同，因為 `headless.sh:79` 本身也用 `&`。

### 2.2 原因

1. `tools/headless.sh:79`：e85d283 把 `exec env ...` 改成 `timeout -k 15 "$T" env ... &`。非互動的 bash 用 `&` 啟動的程式，SIGINT 與 SIGQUIT 是 `SIG_IGN`。`timeout` 與 `env` 不還原，播放程式也就繼承了。
2. `pss_breakdown.sh:56`：`"${cmd[@]}" ... &` 同樣讓 `headless.sh` 從啟動起就忽略 SIGINT。bash 規定：啟動時已忽略的訊號不能再 `trap`。所以 `headless.sh:81` 的 `trap ... INT` 沒有作用，`pss_breakdown.sh:37` 的 `kill -INT "$started"` 送到 `headless.sh` 也沒有作用。
3. `test-play`（`src/bin/omniplay/commands/test_play.rs`）沒有裝 SIGINT handler。`play` 與 `browse` 用 `ctrlc::set_handler` 重新設定 SIGINT，所以不受影響。
4. 錯誤畫面本身不是原因。正常播放時程式也忽略 SIGINT，只是播完會自己結束。播放失敗後畫面等使用者關閉（DEF-TEST-EXIT，REQ-PLAY-087），所以要等到 SIGTERM。

從互動終端機按 Ctrl-C 仍然有效：`headless.sh` 在前景收到 SIGINT，`trap` 轉成 SIGTERM 送給 `timeout`，`timeout` 再轉給播放程式。

## 3. 修正建議（交 lead）

### 3.1 no key（DEF-CDM-PRIVACY）

1. 把 swe-82 在 `HlsLicense::license` 的處理移到共用的地方。Sintel、angel、HLS、`nfpoc`、`bench` 都走同一段：第 1 個訊息是 `08 04` 時，把它送到同一台測試 license 伺服器。從回應的 `SignedMessage`（type 5）取出 field 2，交給 `set_server_certificate`，再開新的 session 取 license。
   - 建議位置：`src/testcontent.rs` 新增 `pub fn license_with_proxy(c, pssh, url)`，`license_for`、`HlsLicense`、`nfpoc`、`bench` 都呼叫它。
   - 不要在 `cdm.rs` 處理，因為要送 HTTP 請求。`cdm.rs` 只把錯誤寫清楚，見第 3 點。
2. `license_for` 在 `update` 後檢查金鑰：沒有任何 `KEY_USABLE` 時回傳錯誤，例如 `license has no usable key (service certificate? N bytes)`。這樣 license 那一步就失敗，不會先播 10 秒。
3. `Cdm::license_challenge`（`src/cdm.rs:230-248`）：訊息是 `08 04` 時，回傳可辨識的錯誤或型別，例如 `CDM asks for a service certificate (privacy mode)`，讓呼叫端決定怎麼處理。Netflix 路徑不會遇到。
4. 真實目錄目前有 `common`。上面的修正合併後不用處理。修正合併前，暫時的做法是刪掉 `~/.local/share/omniplay/cdm/common`，情況 D 證明這樣可以恢復。這是使用者 CDM 狀態的破壞性操作，要不要做由 lead 決定，triage 沒有刪。

驗收：

1. `cargo test --release --locked` 通過，含 `service_certificate_from_signed_message` 與「沒有 usable key 時回傳錯誤」的測試。
2. 用有 `common` 的暫時目錄（照情況 C 建立），經 `tools/headless.sh` 加 `timeout -s TERM 150`：
   - `test-play 30`：log 有 `service certificate N bytes`，播完 `dropped` 照現有條件，沒有 `no key`。
   - `nfpoc test-license`：有 usable key。
3. 用空的暫時目錄，同樣的指令：沒有 `service certificate` 那一行，結果和修正前相同。
4. `tools/regress.sh` 全部 PASS。

### 3.2 SIGINT（併入 DEF-TEST-EXIT 或另開）

1. `tools/headless.sh:79`：在 `env` 加 `--default-signal=INT,QUIT`，讓播放程式的 SIGINT 回到預設行為：
   `timeout -k 15 "$T" env --default-signal=INT,QUIT "${ENV[@]}" "${AUDIO[@]}" "$@" <&0 &`
2. 用 `&` 啟動 `headless.sh` 的 script（例如 `pss_breakdown.sh`）：要停止時送 SIGTERM，或對播放程式本身（`pgrep`）送 SIGINT。不要對 `headless.sh` 送 SIGINT。
3. `test-play` 與其他 `test-*` 指令：播放失敗後自己結束（DEF-TEST-EXIT），就不會等使用者關閉視窗。

驗收：

1. `tools/headless.sh bash -c 'rg SigIgn /proc/self/status'` 印出 `0x1000`，不含 bit 1、2。
2. 非互動 script 用 `&` 啟動 `tools/headless.sh ./target/release/omniplay test-play 120`，第 25 秒對播放程式送 SIGINT：5 秒內結束。
3. 互動終端機按 Ctrl-C：結果和修正前相同。
4. 用 `NFVIEW_UI_SCRIPT` 或 `kill` 測 `play --fake`、`browse --fake` 的 Ctrl-C：結束碼 130，`license end` 只有 1 次，和修正前相同。

## 4. 說明

- 只向公開測試內容的 license 伺服器（Shaka proxy、D1-HLS 的 2 台測試伺服器）送請求。沒有播 Netflix，沒有讀 `~/.config/omniplay/`。
- `~/.local/share/omniplay/` 只看了檔名與時間。情況 B 由程式自己讀取這個目錄，triage 沒有讀檔案內容。
- 輸出檔在 triage 的 scratchpad（`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/990fbfd6-20c5-4c41-9070-aceddd214ee7/scratchpad/priv3/`，`hls.log`、`tp-err2.log` 等）。
