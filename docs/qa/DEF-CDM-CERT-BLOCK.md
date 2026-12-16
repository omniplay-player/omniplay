# qa 報告：DEF-CDM-CERT-BLOCK

- **Issue／PR：** issue #143，PR #145（合併 commit `7ae9ebc`）
- **版本：** `7ae9ebc`，用 `git archive` 取出，在 scratchpad build（08:38）。`omniplay` 與 `nfpoc` 複製出來後，刪除 target。不是 rc。
- **日期：** 2026-12-15 08:31～08:43
- **執行環境：**
  - 公開測試內容：每次都用暫時的 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME`，經主 tree 的 `tools/headless.sh`。
  - Netflix：lead 核准的租約（DEF-CDM-CERT-BLOCK，到 08:46）。用真的 `HOME` 與 `XDG_DATA_HOME`（lead 指示），經 `tools/nflease.py run`。
- **結論：** PASS（REQ-PLAY-086 的驗收 (1)～(3)，issue 補充 2～4，lead 要求的 Netflix 確認）。(2) 的「按 `Q`」沒有驗證，見說明。

## 結果

| 條件 | 結果 | 證據 |
|---|---|---|
| (1) 逾時 | PASS | `cargo test`：`319 passed; 0 failed; 1 ignored`（合併前 310）。有 `set_server_certificate_times_out`、`update_service_certificate_times_out`、`service_certificate_format`、`service_certificate_request_is_an_error` |
| (2) 格式錯誤 | PASS | `NFVIEW_HLS_RAW_CERT=1 test-hls cenc 30`：log 有 `service certificate format: SignedMessage type 5, 714 bytes (need field 2)`。畫面顯示錯誤（t=0.005），3 秒後自己關閉。結束碼 1，不是 124。從啟動到結束 6.5 秒 |
| (3) 不設變數 | PASS | `test-hls cenc 30`：第 1 個畫面 t=0.475。`frames: shown=750 dropped=0 (0.00%)`，`cdm: nonmono=0 decode_errors=0`，結束碼 0 |
| 補充 2 情況 C 的建立 | PASS | 暫時目錄：`nfpoc test-license`（5 個 usable）→ `test-hls cbcs 15`（結束碼 0）。之後 CDM 目錄有 1 個 `common` |
| 補充 2 `nfpoc test-license` | PASS | 同一個目錄：`session opened (message type 0, 2 bytes)` 1 次，`service certificate 714 bytes to the same session (CDM privacy mode)`，`service certificate installed; session message type 0, 2068 bytes`。license 1228 bytes，5 個 usable |
| 補充 2 `test-play 30` | PASS | 同一個目錄：session 建立 1 次，certificate 送進同一個 session，challenge 2176 bytes。沒有 `no key`。`frames: shown=720 dropped=0`，`decode_errors=0`，結束碼 0 |
| 補充 3 regress | PASS | `--base <58846d6 的結果>`：`summary pass=16 diff=0`，`load_max=2.97 lowload=1`。clippy 依 platform 的結果：exit 0 |
| 補充 4 log 的內容 | PASS | certificate、challenge、license 只有位元組數。所有播放 log 中，64 字元以上的 base64 與 40 字元以上的十六進位字串都是 0 筆 |
| Netflix（lead 要求） | PASS | 片子 81205851，90 秒。`license ok: 2 usable key(s)`。第 1 個畫面 t=0.596，聲音 t=1.106。跳轉到 600 秒，`resume_ms=208`。`frames: shown=2126 dropped=0 (0.00%)`，`decode_errors=0`。按 `Q` 後 `license released`，結束碼 0。log 的登入資料關鍵字 0 筆，帶參數的網址 0 筆 |

## 說明

- (2) 的「按 `Q`，10 秒內程序結束」沒有驗證。DEF-TEST-EXIT 合併後，`test-hls` 在錯誤 3 秒後自己結束，按鍵沒有機會送出。結束碼 1 與「不是 124」已確認。
- 補充 2 寫「log 只有 1 次 session 建立後的關閉」。log 沒有關閉 session 的行，所以只確認「建立 1 次」。
- Netflix 的 log 有 2 行 `[cdm] session opened (message type 0, 1704 bytes)`。Netflix 的路徑先設定 service certificate，不在 privacy mode 的處理範圍內，所以 2 行不是本任務的問題。2 次建立的原因 qa 沒有查，記錄給 lead 參考。
- Netflix 播放結束後，08:40:32 執行 `tools/nflease.py return`，`holder: none`。

## 原始資料

- 記錄：scratchpad 的 `cb.log`、`cb/*.log`、`cb/regress.txt`、`nfcb.log`、`nfcb/p1.log`（金鑰 id 已遮）。
- 腳本：scratchpad 的 `cb.sh`、`nfcb.sh`。

## v0.4.0-rc.1 重測

- **版本：** v0.4.0-rc.1（`526e24b`）
- **執行檔：** `~/.local/bin/omniplay-rc`（`/home/foxdie/.local/opt/omniplay/v0.4.0-rc.1/omniplay`，sha256 開頭 `7948add908d8798e`）
- **判定：** PASS（不用帳號的範圍）
- **日期：** 2026-12-17 00:31～00:37
- **執行環境：** 每次都用新的暫時 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME`。設 `OMNIPLAY_NO_AUDIO=1`。視窗經主 tree 的 `tools/headless.sh`。負載（`/proc/loadavg` 1 分鐘值）22.17～35.33。只用公開測試內容。

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| (1) 逾時 | PASS | rc 的 `cargo test --release --locked`（platform，`docs/releases/v0.4.0-rc.1.log`，`526e24b`）：lib 587 passed，0 failed，4 ignored。omniplay bin 19 passed。rc 沒有跑 clippy，clippy 以合併時 platform 的結果為準 |
| (2) 格式錯誤 | PASS | `NFVIEW_HLS_RAW_CERT=1 test-hls cenc 30`：log 有 `service certificate format: SignedMessage type 5, 714 bytes (need field 2)`。畫面顯示錯誤（t=0.016），t=3.019 自己關閉。結束碼 1，不是 124。從啟動到結束 7.4 秒 |
| (3) 不設變數 | PASS | `test-hls cenc 30`：結束碼 0。第 1 個畫面 t=1.434。`frames: shown=751 dropped=1 (0.13%)`，`cdm: nonmono=0 decode_errors=0` |
| 補充 2 情況 C 的建立 | PASS | 暫時目錄跑 `test-hls cbcs 15`（結束碼 0）。之後 CDM 目錄有 1 個 `common` |
| 補充 2 `test-play 30` | PASS | 同一個目錄：`session opened` 1 次。`service certificate 714 bytes to the same session (privacy mode)`，challenge 2176 bytes。`no key` 0 筆。`frames: shown=721 dropped=0`，`decode_errors=0`，結束碼 0 |
| 補充 3 regress | PASS | qa-2 的 rc regress：`summary pass=16 diff=0`，`load_max=35.45 lowload=1`（`--max 99 --hold 1`，`--base` 是 platform 的 m187 結果） |
| 補充 3 clippy | PASS | rc 的 `cargo test --release --locked`（platform，`docs/releases/v0.4.0-rc.1.log`，`526e24b`）：lib 587 passed，0 failed，4 ignored。omniplay bin 19 passed。rc 沒有跑 clippy，clippy 以合併時 platform 的結果為準 |
| 補充 4 log 的內容 | PASS | 本次所有播放 log 中，64 字元以上的 base64 與 40 字元以上的十六進位字串 0 筆 |

### 沒有重測的項目

- 補充 2 的 `nfpoc test-license`（2 次）：rc 套件只有 `omniplay`，沒有 `nfpoc`。情況 C 改成只用 `test-hls cbcs 15` 建立。
- (2) 的「按 `Q`」：和原報告相同，`test-hls` 在錯誤 3 秒後自己結束。
- Netflix 的確認：qa 在 rc 套件的 n3 做完，見下方「Netflix 確認」。

### 原始資料

- 記錄：qa-2 scratchpad 的 `B1/hls/raw.log`、`ok.log`、`c2.log`、`c4.log`。
- 腳本：`B1/hls.sh`。

### Netflix 確認（qa）

- pm 判定併進 Netflix 播放（`handoff/RC-v0.4.0-pm.md` 第 2 節）。用 rc 套件的 n3（`docs/qa/rc-suite.md`）。
- **租約：** Netflix 主租約 `RC-v0.4.0`。2026-12-17 01:11:54，片子 81205851，`omniplay-rc play`，經主 tree 的 `tools/headless.sh`。

| 項目 | 判定 | 證據 |
|---|---|---|
| `license ok` | PASS | `license ok: 2 usable key(s)` |
| 跳轉 | PASS | 第 15 秒跳到 600 秒：`seek first frame pts=600.016s (target 600.000s) after 254 ms` |
| `license released` | PASS | 第 30 秒按 `Q`，`license released`，結束碼 0。`frames: shown=681 dropped=0` |

### Netflix 確認（qa，第 2 段）

- **租約與執行檔：** 第 2 段 `RC-v0.4.0-seg2`。`omniplay-rc`（sha256 開頭 `7948add908d8798e`），經主 tree 的 `tools/headless.sh`。使用者的 `omniplay-dev browse`（PID 22373）執行中，照決定 107 第 6 項不算佔用。
- e（2026-12-17，01:45 結束），片子 81343882，從 `browse` 播放 60 秒後按 `Esc`。

| 項目 | 判定 | 證據 |
|---|---|---|
| `license ok` | PASS | `license ok: 2 usable key(s)` |
| 跳轉 | PASS | 書籤跳轉 `seek first frame pts=3515.012s (target 3515.000s) after 1346 ms`。點進度列跳轉 `after 184 ms` |
| `license released` | PASS | `play end … via=Esc license released release_ms=211` |
