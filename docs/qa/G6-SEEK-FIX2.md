# qa 報告：G6-SEEK-FIX2

- **Issue：** issue #107（合併 commit `a84161e`）
- **版本：** main `61529cb`（含 `a84161e`）。build 到 scratchpad（01:20:31）。不含 `ac541f1`，所以不會搬移真的目錄。不是 rc。
- **日期：** 2026-12-15 01:21～06:45
- **執行環境：** 判定量測都經 `tools/lowload.sh --max 4` 與 `tools/headless.sh`。內容是 Sintel（公開測試內容）。另播 2 次 Netflix 做功能檢查（lead 核准的租約）。
- **結論：** 依新判定值 `resume_ms - (v_ttfb - v_req)`（c331d3c），條件 1、2 PASS，見「新判定值」。原判定值有 3 筆超過 1000 ms，原因是測試內容主機的回應時間。條件 3、4 PASS。條件 5 的 CPU PASS，PSS 超過 300 MiB，但和修正前的 main 相同（TD-PSS-VULKAN 處理）。條件 6 依 platform PASS。

## 結果

| 條件 | 結果 | 證據 |
|---|---|---|
| 1 播放中跳轉 | FAIL | 2 次都 `lowload=1`。非 fragment 開頭的 14 筆都 ≤ 3000 ms（最大 2343）。fragment 開頭（96、400、716）6 筆中 2 筆超過 1000 ms：run1 400 → 1139，run2 96 → 1221 |
| 2 暫停中跳轉 | FAIL | 有效的 1 次（run2，`lowload=1`）：300 → 878、716 → 1336、96 → 543、400 → 334。716 超過 1000 ms。run1 `lowload=0`，run3 因 DEF-CDM-PRIVACY 播放失敗，2 次都不採用 |
| 3 `lowres` 記錄 | PASS | 每次跳轉都有 `seek lowres=on generation N`。播放中跳轉都有 `seek lowres end generation N: back to 1920x818 at pts=...`，切回時間 823.7～4888.0 ms。暫停中連續跳轉時，只有最後 1 次在恢復播放後切回（7712.8 ms，含暫停時間）。Netflix 沒有低解析度軌，記錄 `lowres=off reason=notrack` |
| 4 回歸 | PASS | main `0409cea`（含 `a84161e`）的 `tools/regress.sh --base <v0.3.0-rc.1 的結果>`：`summary pass=16 diff=0`，`load_max=3.35 lowload=1`。包含 `test-play 30` |
| 5 CPU、PSS | CPU PASS，PSS 超過 | 有效的 1 次（run1，`lowload=1`，`partial=0`）：`cpu_avg=28.6%`、`pss_avg=326MiB`。上限 40%、300 MiB。修正前的 main 單獨 `test-play` 是 325～326 MiB（TD-PSS-VULKAN 列），沒有變差。run2 `lowload=0`、run3 因 DEF-CDM-PRIVACY 播放失敗，不採用 |
| 6 build、test、clippy | PASS | 依 platform 的結果（`docs/test-reports/G6-SEEK-FIX2.md`） |

### 超過 1000 ms 的原因

3 筆超過門檻的樣本，時間都花在影片 Range 請求的第一個位元組（`v_ttfb`）。收到資料後到第一個畫面只要 20～200 ms。

| 樣本 | `v_ttfb` | `v_frame` | `v_bytes` |
|---|---|---|---|
| 條件 1 run1 400 | 1049.7 | 1071.3 | 347045 |
| 條件 1 run2 96 | 1119.5 | 1157.5 | 315959 |
| 條件 2 run2 716 | 1125.1 | 1320.8 | 465421 |

同一個目標的其他樣本 `v_ttfb` 是 231.9～574.6 ms。修正後第 1 個片段只有 0.3～0.5 MB（修正前約 1.7～2.0 MB），下載量已經不是主因。剩下的延遲來自測試內容主機的回應時間。程式沒辦法再縮短。是否接受，由 pm 判定。

### 新判定值（補記，不重測）

sa 把判定值改成 `resume_ms - (v_ttfb - v_req)`（c331d3c）。暫停中跳轉用 `frame_ms` 代替 `resume_ms`。下表的數字都從原始 log 的 `[seek]` 行與 `[seek-trace]` 行複製後計算。

| 樣本 | `resume_ms` 或 `frame_ms` | `v_req` | `v_ttfb` | `v_ttfb - v_req` | 新判定值 | 門檻 1000 ms |
|---|---|---|---|---|---|---|
| 條件 1 run1 400 | 1139 | 1.3 | 1049.7 | 1048.4 | 90.6 | PASS |
| 條件 1 run2 96 | 1221 | 2.6 | 1119.5 | 1116.9 | 104.1 | PASS |
| 條件 2 run2 716 | 1336（`frame_ms`） | 0.7 | 1125.1 | 1124.4 | 211.6 | PASS |

3 筆都 ≤ 1000 ms。依新判定值，條件 1、2 PASS。

### 每次的 `[seek]` 行

條件 1 run1（`load_max=3.58 lowload=1`）：

| 目標 | `frame_ms` | `resume_ms` |
|---|---|---|
| 309.7 | 751 | 798 |
| 96 | 293 | 340 |
| 420.1 | 417 | 464 |
| 443.7 | 918 | 970 |
| 400 | 1087 | 1139 |
| 548.9 | 835 | 881 |
| 460.7 | 751 | 798 |
| 793.4 | 2296 | 2343 |
| 716 | 794 | 840 |
| 652.4 | 919 | 965 |

條件 1 run2（`load_max=3.43 lowload=1`）：

| 目標 | `frame_ms` | `resume_ms` |
|---|---|---|
| 309.7 | 918 | 965 |
| 96 | 1169 | 1221 |
| 420.1 | 292 | 339 |
| 443.7 | 793 | 845 |
| 400 | 460 | 511 |
| 548.9 | 835 | 887 |
| 460.7 | 1294 | 1341 |
| 793.4 | 1377 | 1424 |
| 716 | 710 | 762 |
| 652.4 | 918 | 965 |

`sync_p95_2s` 都是 0.1。丟棄畫面 0.27%、0.09%。`cdm: nonmono=0 decode_errors=0`。

## Netflix 功能檢查

- 租約由 lead 核准。2 次都 `license ok`，結束時 `license released`。
- s1（`play`）：4 次跳轉，`resume_ms` 673、1640、1276，第 4 次結束前 `resume_ms=-`。
- s2（瀏覽頁 → 播放）：3 次跳轉，`resume_ms` 1291、330、369。`play end ... license released`。
- Netflix 沒有低解析度軌，走原本的路徑（`reason=notrack`），沒有錯誤。

## 發現

1. **測試內容拿不到金鑰（DEF-CDM-PRIVACY）。** ac2 run3（05:19）與 perf run3（約 05:59）開始時都記錄 `seek lowres=off reason=nokey`，之後 `CDM Decrypt status 2 (2 = no key)`，播放停止。這 2 次用真的 CDM 資料目錄。02:42 起這個目錄有 1 個 `common` 檔，CDM 進入 privacy mode，測試內容的 license 沒有金鑰（`docs/triage/DEF-CDM-PRIVACY.md`）。06:3x 的重測用暫時的 `XDG_DATA_HOME`，結果正常：`key of the low-resolution file usable`，360 張畫面，0 丟棄。不是本修正的缺陷，也不是外部 license 服務的問題（lead 更正，issue #107）。D1-HLS 合併前，qa 的測試內容實測一律用暫時的 `XDG_DATA_HOME`。
2. **`test-play` 在解密失敗後沒有結束。** perf run3 印出解密失敗後，`test-play 80` 一直沒有結束，到 `tools/headless.sh` 的 1800 秒上限才停（`HEADLESS TIMEOUT 1800 s`，結束碼 124）。同一個錯誤在 `test-seek` 會結束（`playback over (error or limit)`）。播放器在等使用者關閉視窗。無人值守的 `test-play` 必須在錯誤後結束。這個問題不在本任務範圍，lead 已登錄為 DEF-TEST-EXIT。

## 原始資料

- 記錄：scratchpad 的 `g6f2.log`、`g6f2/c1_1.log`、`g6f2/c1_2.log`、`g6f2/ac2_1.log`～`ac2_3.log`、`g6f2/perf_1.log`～`perf_3.log`、`g6nf/s1.log`、`g6nf/s2.log`、`rdirs/regress2.log`、`kc/kc.out`。

## v0.3.1-rc.1 實測

- **版本：** v0.3.1-rc.1（`fa3da49`）
- **執行檔：** `~/.local/bin/nfview-rc`（`/home/foxdie/.local/opt/nfplay/v0.3.1-rc.1/nfview`，sha256 開頭 `203d4e9a7621f1e8`）。基準是 v0.3.0-rc.1 的 `nfview`。
- **日期：** 2026-12-15 17:14～19:11
- **執行環境：** 每次都用暫時的 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME`。量測都經 `tools/lowload.sh --max 4` 與主 tree 的 `tools/headless.sh`。只用 Sintel。這次沒有播 Netflix。
- **結論：** PASS（條件 1～6）。判定值是 `resume_ms - (v_ttfb - v_req)`（c331d3c），暫停中跳轉用 `frame_ms`。

| 條件 | 結果 | 證據 |
|---|---|---|
| 1 播放中跳轉 | PASS | 2 次，各 10 筆，都是 `lowload=1`（`load_max` 3.86、3.56）。判定值最大：run1 851.6 ms（793.4），run2 986.2 ms（793.4）。20 筆都 ≤ 1000 ms |
| 2 暫停中跳轉 | PASS | 2 次，各 4 筆。判定值最大：run1 230.3 ms（716，`lowload=0`，`load_max=4.03`），run2 181.1 ms（716，`lowload=1`）。run1 通過門檻，依決定 79 採用 |
| 3 `lowres` 記錄 | PASS | 28 次跳轉都有 `seek lowres=on generation N`。2 次都有 `key of the low-resolution file usable`。播放中跳轉都有 `seek lowres end generation N: back to 1920x818`，切回時間 937.1～4655.3 ms。暫停中連續跳轉時，只有最後 1 次在恢復播放後切回（7713.1、7719.1 ms，含暫停時間）。沒有 `no key` |
| 4 回歸 | PASS | rc 的 `tools/regress.sh --base <v0.3.0-rc.1 的結果>`：`summary pass=16 diff=0`。`play.p95_err_ms=0.7`、`play.dropped_pct=0.00`、`play.nonmono=0`。2 版都是 `lowload=0`（`load_max` 4.46、7.79），依決定 79 採用 |
| 5 CPU、PSS | PASS | rc 的 `test-play` 量 60 秒 2 次：`cpu_avg` 29.9%、28.8%，`pss_avg` 246、243 MiB。上限 40%、300 MiB。2 次都是 `lowload=0`（`load_max` 5.14、4.56），`partial=0`。依決定 79 採用。main build 時超過的 PSS，這版加了 TD-PSS-VULKAN，已在門檻內 |
| 6 build、test | PASS | 依 platform 的 rc log（`docs/releases/v0.3.1-rc.1.log`）：4 組 `test result: ok`，lib 279 passed，0 failed。`engine::tests::seek_trace_keeps_the_first_write_of_a_generation` ok |

- 丟棄畫面：條件 1 是 1／1136、0／1132。條件 2 是 0。4 次都是 `cdm: nonmono=0 decode_errors=0`，結束碼 0。
- `sync_p95_2s` 都是 0.1。

判定值（條件 1）：

| 目標 | run1 `resume_ms` | run1 `v_ttfb - v_req` | run1 判定值 | run2 `resume_ms` | run2 `v_ttfb - v_req` | run2 判定值 |
|---|---|---|---|---|---|---|
| 309.7 | 1179 | 533.1 | 645.9 | 1180 | 532.4 | 647.6 |
| 96 | 600 | 491.6 | 108.4 | 928 | 801.9 | 126.1 |
| 420.1 | 511 | 391.2 | 119.8 | 346 | 249.2 | 96.8 |
| 443.7 | 928 | 385.2 | 542.8 | 887 | 351.8 | 535.2 |
| 400 | 422 | 320.7 | 101.3 | 340 | 245.5 | 94.5 |
| 548.9 | 965 | 466.4 | 498.6 | 1054 | 532.8 | 521.2 |
| 460.7 | 924 | 344.9 | 579.1 | 762 | 263.9 | 498.1 |
| 793.4 | 1341 | 489.4 | 851.6 | 1471 | 484.8 | 986.2 |
| 716 | 929 | 609.2 | 319.8 | 808 | 540.5 | 267.5 |
| 652.4 | 887 | 461.8 | 425.2 | 1179 | 665.0 | 514.0 |

判定值（條件 2，`frame_ms`）：

| 目標 | run1 `frame_ms` | run1 `v_ttfb - v_req` | run1 判定值 | run2 `frame_ms` | run2 `v_ttfb - v_req` | run2 判定值 |
|---|---|---|---|---|---|---|
| 300 | 502 | 414.0 | 88.0 | 627 | 502.2 | 124.8 |
| 716 | 668 | 437.7 | 230.3 | 1169 | 987.9 | 181.1 |
| 96 | 543 | 482.6 | 60.4 | 543 | 489.2 | 53.8 |
| 400 | 292 | 243.1 | 48.9 | 417 | 384.6 | 32.4 |

- 原本的 `resume_ms` 有 6 筆超過 1000 ms（最大 1471）。扣掉測試內容主機的回應時間後都 ≤ 1000 ms，和 main build 的結果相同。
- 沒有驗證：Netflix 的跳轉（這次沒有申請租約）。main build 已用 Netflix 做過功能檢查，見上方。

原始資料：scratchpad 的 `rc031.log`、`rc031/c1_*.log`、`rc031/ac2_*.log`、`rc031/m*-tp-new.*`、`rc031/regress-*.log`（本機，沒有 commit）。腳本是 `rc031.sh`。

## v0.4.0-rc.1 重測

- **版本：** v0.4.0-rc.1（`526e24b`）
- **執行檔：** `~/.local/bin/omniplay-rc`（`/home/foxdie/.local/opt/omniplay/v0.4.0-rc.1/omniplay`，sha256 開頭 `7948add908d8798e`）
- **判定：** PASS（不用帳號的範圍）
- **日期：** 2026-12-17 00:51～01:04
- **執行環境：** 每次都用暫時的 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME`（`XDG_DATA_HOME` 是空的，避開 DEF-CDM-PRIVACY）。跳轉與量測都經 `tools/lowload.sh --max 99 --hold 1` 與主 tree 的 `tools/headless.sh`，一次只跑 1 個，播放有聲音（送到 headless.sh 的 null sink）。只用 Sintel，沒有播 Netflix。播放器是 scratchpad 的 `D1/bin/omniplay`（rc 執行檔的複本，sha256 開頭 `7948add908d8798e`），讓量測的 pattern 只比對 qa-2 自己的程序。本機 load 約 15～27（其他 agent 同時在測試）。判定值是 `resume_ms - (v_ttfb - v_req)`（c331d3c），暫停中跳轉用 `frame_ms`。

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| 1 播放中跳轉 | PASS | 2 次，各 10 筆，都是 `lowload=1`（`load_max` 26.51、16.23）。判定值最大：run1 975.6 ms（793.4），run2 918.2 ms（716）。20 筆都 ≤ 1000 ms |
| 2 暫停中跳轉 | PASS | 2 次，各 4 筆，都是 `lowload=1`（`load_max` 15.63、17.18）。判定值最大：run1 173.9 ms（716），run2 235.2 ms（716） |
| 3 `lowres` 記錄 | PASS | 28 次跳轉都有 `seek lowres=on generation N`。4 次都有 `key of the low-resolution file usable`，沒有 `no key`。播放中跳轉的 `seek lowres end ... back to 1920x818`：19 筆，切回時間 995.4～4591.8 ms。run2 的 generation 9（716）沒有 `lowres end` 行，5 秒後下一次跳轉（652.4）已經開始。暫停中連續跳轉時，只有最後 1 次在恢復播放後切回（7713.7、7738.6 ms，含暫停時間） |
| 4 回歸 | PASS | qa-2 的 rc regress：`summary pass=16 diff=0`，`load_max=35.45 lowload=1`（`--max 99 --hold 1`，`--base` 是 platform 的 m187 結果） |
| 5 CPU、PSS | PASS | rc 的 `test-play` 量 60 秒 2 次：`cpu_avg` 35.5%、36.2%，`pss_avg` 212、205 MiB。上限 40%、300 MiB。2 次都是 `lowload=1`（`--max 99`），`load_max` 16.20、15.61，`partial=0`。數字和 TD-PSS-VULKAN 的 rc 一節共用 |
| 6 build、test | PASS | rc 的 `cargo test --release --locked`（platform，`docs/releases/v0.4.0-rc.1.log`，`526e24b`）：lib 587 passed，0 failed，4 ignored。omniplay bin 19 passed。rc 沒有跑 clippy，clippy 以合併時 platform 的結果為準 |

- 丟棄畫面：條件 1 是 `shown=1103 dropped=1`、`shown=1107 dropped=0`。條件 2 是 0。4 次都是 `cdm: nonmono=0 decode_errors=0`，結束碼 0。
- 條件 1 的 `sync_p95_2s` 是 0.1～1.6（v0.3.1-rc.1 都是 0.1）。這次 load 是 15～27，v0.3.1-rc.1 是 3～4。
- 原本的 `resume_ms` 有 6 筆超過 1000 ms（最大 1596）。扣掉測試內容主機的回應時間後都 ≤ 1000 ms，和 v0.3.1-rc.1 的結果相同。
- 文件比對：`git diff a84161e 526e24b -- src/engine.rs` 是 1664 行（之後其他任務的改動）。

判定值（條件 1）：

| 目標 | run1 `resume_ms` | run1 `v_ttfb - v_req` | run1 判定值 | run2 `resume_ms` | run2 `v_ttfb - v_req` | run2 判定值 |
|---|---|---|---|---|---|---|
| 309.7 | 1092 | 439.1 | 652.9 | 842 | 255.4 | 586.6 |
| 96 | 897 | 406.6 | 490.4 | 381 | 267.0 | 114.0 |
| 420.1 | 548 | 346.4 | 201.6 | 1018 | 340.7 | 677.3 |
| 443.7 | 967 | 312.1 | 654.9 | 1351 | 793.3 | 557.7 |
| 400 | 465 | 347.4 | 117.6 | 465 | 367.7 | 97.3 |
| 548.9 | 968 | 505.9 | 462.1 | 846 | 413.9 | 432.1 |
| 460.7 | 842 | 348.5 | 493.5 | 673 | 225.6 | 447.4 |
| 793.4 | 1596 | 620.4 | 975.6 | 1259 | 403.1 | 855.9 |
| 716 | 843 | 542.6 | 300.4 | 1336 | 417.8 | 918.2 |
| 652.4 | 969 | 412.7 | 556.3 | 889 | 404.8 | 484.2 |

判定值（條件 2，`frame_ms`）：

| 目標 | run1 `frame_ms` | run1 `v_ttfb - v_req` | run1 判定值 | run2 `frame_ms` | run2 `v_ttfb - v_req` | run2 判定值 |
|---|---|---|---|---|---|---|
| 300 | 961 | 892.4 | 68.6 | 420 | 284.5 | 135.5 |
| 716 | 961 | 787.1 | 173.9 | 501 | 265.8 | 235.2 |
| 96 | 1003 | 929.2 | 73.8 | 295 | 233.9 | 61.1 |
| 400 | 292 | 229.4 | 62.6 | 292 | 249.2 | 42.8 |

### 沒有重測的項目

- Netflix 的跳轉功能檢查（main 驗收時的 s1、s2）：要 Netflix 租約，不在這次的範圍。

原始資料：scratchpad 的 `D1/perf.sh`、`D1/perf.log`、`D1/perf/c1_*.log`、`D1/perf/ac2_*.log`、`D1/perf/m*-tp.*`（本機，沒有 commit）。

### Netflix 跳轉檢查（qa）

- pm 判定併進 Netflix 播放，和 DEF-CDM-CERT-BLOCK 同一次跳轉（rc 套件的 n3，`docs/qa/rc-suite.md`）。
- 2026-12-17 01:11:54，Netflix 主租約 `RC-v0.4.0`，片子 81205851，`omniplay-rc play`。播放中第 15 秒跳到 600 秒，1 次。
- 結果：`frame_ms=254 resume_ms=260 sync_p95_2s=1.1ms`，`first_pts=600.016`。`resume_ms` 本身就 ≤ 1000 ms。
- `seek lowres=off reason=notrack`：這部片沒有低解析度的軌，不走 `lowres`。
- 判定：PASS（功能檢查）。

### Netflix 跳轉檢查（qa，第 2 段）

- **租約與執行檔：** 第 2 段 `RC-v0.4.0-seg2`。`omniplay-rc`（sha256 開頭 `7948add908d8798e`），經主 tree 的 `tools/headless.sh`。使用者的 `omniplay-dev browse`（PID 22373）執行中，照決定 107 第 6 項不算佔用。
- e，片子 81343882，`browse` 播放 60 秒。
- 書籤跳轉：`frame_ms=1346 resume_ms=1353 sync_p95_2s=3.1ms`。
- 點進度列跳轉：`seek frame shown … latency=184ms`。
- 2 次都是 `seek lowres=off reason=notrack`。
- 判定：PASS（功能檢查）。書籤跳轉的 `resume_ms` 超過 1000 ms，是開始播放時的跳轉，記錄供參考。
