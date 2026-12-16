# qa 報告：DEF-UX-NEXT-TRANSITION

- **Issue／PR：** issue #241，PR #245（合併 commit `fcd15ac`）
- **需求：** REQ-UX-035，lead 決定 88
- **版本：** qa 用 `git archive fcd15ac` 自己 build 的 `omniplay`（sha256 開頭 `7948add908d8798e`，和 platform 的 build 相同）。改前的版本是 omniplay-dev `4ec81d7`。
- **日期：** 2026-12-16（21:17～21:50）
- **判定：** PASS（`--fake` 的範圍）

## 測試條件

- 只用 `browse --fake tests/fixtures/browse`。沒有送 Netflix 或 Disney+ 的請求。
- 每次用新的暫時 `HOME` 與 `XDG_*`，設 `OMNIPLAY_NO_AUDIO=1`。開視窗的指令加主 tree 的 `tools/headless.sh`。
- 11 種情況用 swe-130 的 `cases.sh`、`run.sh`、`check.py`（從 platform 的 scratchpad 複製，內容沒有改）。只用按鍵、`tap`、`start-fail`、`start-delay`。
- 截圖用 `magick identify` 量尺寸與平均亮度，再由 qa 看圖確認。

## 結果

| 驗收 | 項目 | 結果 |
|---|---|---|
| 4 | `cargo test --release --locked` | exit 0。lib 587 passed、4 ignored、0 failed（合併前 583）。`omniplay` 執行檔 19 passed |
| 4 | 新增的測試 | `player_next::tests::next_at_the_end`、`browse::tests::next_label_and_season_retry`、`transit_fail_and_back`、`injected_start` 都是 ok |
| 1、3 | 11 種情況 | 11 個都 exit 0 |
| REQ-MSV-061 | 用 REQ-MSV-061 的 2 個搜尋式搜尋 12 個 log | 0 個檔案 |

每次轉場（`check.py` 的輸出）：

| 情況 | 換集 | 記錄的格數，有頁面繪製的格數 | 全螢幕／焦點 開始→結束 | license 順序（released → request） | 開始到新集第 1 格 |
|---|---|---|---|---|---|
| 1 同季，倒數結束 | 89000101 → 89000102 | 12，0 | true/true → true/true | 37.291 → 37.826 | 1.205 s |
| 2 跨季，`N` | 89000104 → 89000201 | 27，0 | true/true → true/true | 18.012 → 19.049 | 1.678 s |
| 3 沒有片尾時間 | 95001000 → 95001001 | 11，0 | true/true → true/true | 28.414 → 28.938 | 1.178 s |
| 4 選集面板選第 3 集 | 89000101 → 89000103 | 18，0 | true/true → true/true | 18.011 → 18.547 | 1.210 s |
| 5a 慢啟播（`start-delay=5`） | 89000101 → 89000102 | 11，0 | true/true → true/true | 18.020 → 23.549 | 6.177 s |
| 5b 慢載入下一季（`--fake-delay-ms 5000`） | 89000104 → 89000201 | 12，0 | true/true → true/true | 45.016 → 50.529 | 6.183 s |
| 6 觀看片尾（`W`） | 沒有換集 | 沒有轉場 | — | — | — |
| 7 啟播失敗後重試 | 89000101 → 89000102 | 26，0 | true/false → true/true（見下方） | 18.013 → 22.512 | 5.137 s |
| 7b 啟播失敗後返回 | — | 6，0 | — | — | `back via=Enter` |
| 8 轉場中按 `Esc` | — | 5，0 | — | — | `back via=Esc` |
| 9 連播確認，第 1～3 次 | 89000101 → 102 → 103 → 104 | 5、4、3，0 | 3 次都是 false/true → false/true | 3 次都是 released 在前 | 1.146、1.115、1.116 s |

- 每次轉場的 `end` 行都是 `details_draws=0 list_draws=0`。license 順序 `check.py` 都判定 OK。
- 5a、5b 扣掉注入的 5 秒後約 1.2 s，在既有的 10 秒上限內。
- 情況 7 的焦點：這次開始時是 `focused=false`。用同一個執行檔再跑情況 7 共 3 次，開始與結束都是 `focused=true`。platform 的那次也是 true。`focused=false` 出現在轉場開始前（無頭顯示上切換全螢幕後的視窗焦點），不是轉場造成的。結束時是 true。

## 畫面

| 截圖 | 改前（`4ec81d7`，情況 2） | 改後 |
|---|---|---|
| 換集中 | 1280×720 詳細頁，選集清單上疊「準備播放… Esc：取消」 | 1920×1080 黑底，「接力測試影集　第 2 季第 1 集」與「準備播放下一集…　Esc：取消」 |
| 啟播失敗（情況 7） | — | 1920×1080 黑底，集名、「無法播放：測試注入的啟動失敗。」、「重試」「返回」按鈕、按鍵說明 |
| 返回（7b、8） | — | 1280×720 詳細頁 |

- 改後轉場期間的 59 張截圖都是 1920×1080，平均亮度 0.251～0.261（含 alpha 的平均。黑底 RGB 是 0，alpha 是 1）。改前的 3 張是 1280×720，平均 0.358～0.360。

## 沒有驗證的項目

- Netflix 真實影集的連續 2 集與跨季：等使用者試看結束後，qa 實測（lead 在 issue 的留言）。
- X11 換集後離開全螢幕時的視窗位置還原（PR 的已知限制）：qa 的無頭顯示是 Wayland（KWin），不能測。
- `docs/usage.md` 第 477、478 行和新行為不同（PR 的已知限制），要另派文件修改。
- clippy、regress：qa 沒有重跑，以 platform 的結果為準（`docs/test-reports/DEF-UX-NEXT-TRANSITION.md`）。

## v0.4.0-rc.1 重測

- **版本：** v0.4.0-rc.1（`526e24b`）
- **執行檔：** `~/.local/bin/omniplay-rc`（`/home/foxdie/.local/opt/omniplay/v0.4.0-rc.1/omniplay`，sha256 開頭 `7948add908d8798e`）
- **判定：** PASS（含 Netflix 真實影集的連續 2 集與跨季）
- **日期：** 2026-12-17 00:32～00:42
- **執行環境：** 11 種情況用 main 驗收的 `cases.sh`、`run.sh`、`check.py`（複製）。`run.sh` 只改 1 行：工作目錄改成 `526e24b` 的假資料。每次用新的暫時 `HOME` 與 `XDG_*`，設 `OMNIPLAY_NO_AUDIO=1`。開視窗的指令加主 tree 的 `tools/headless.sh`。load 開始 32.29，結束 20.05。

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| 1、3：11 種情況 | PASS | 11 個都 exit 0 |
| 4：`cargo test` | — | rc 的 `cargo test --release --locked`（platform，`docs/releases/v0.4.0-rc.1.log`，`526e24b`）：lib 587 passed，0 failed，4 ignored。omniplay bin 19 passed。rc 沒有跑 clippy，clippy 以合併時 platform 的結果為準 |
| 換集中不畫詳細頁 | PASS | 每次轉場的 `frame` 行與 `end` 行都是 `details_draws=0 list_draws=0` |
| license 順序 | PASS | `check.py` 對 10 次換集都判定 `order=OK`（released 在前，request 在後） |
| 全螢幕與焦點不變 | PASS | 每次轉場的開始與結束狀態相同（`same_state=yes`），見下表 |
| 啟播失敗與返回 | PASS | 情況 7：`next transition failed`，按 `Enter` 重試後播放第 2 集。7b：`back via=Enter`。8：`back via=Esc`。7b 與 8 的截圖是 1280×720 詳細頁 |
| 觀看片尾 | PASS | 情況 6：`countdown cancelled via=W (watch the credits)`，沒有轉場 |
| 畫面 | PASS | 轉場開始後的 45 張截圖都是 1920×1080，平均亮度 0.251～0.261（黑底）。截圖有集名與「準備播放下一集…　Esc：取消」。失敗畫面有「無法播放：測試注入的啟動失敗。」「重試」「返回」 |
| REQ-MSV-061 | PASS | 2 個搜尋式搜尋 11 個 log，0 個檔案 |

每次轉場（`check.py` 的輸出）：

| 情況 | 換集 | 記錄的格數，有頁面繪製的格數 | 全螢幕／焦點 開始→結束 | license 順序（released → request） | 開始到新集第 1 格 |
|---|---|---|---|---|---|
| 1 同季，倒數結束 | 89000101 → 89000102 | 9，0 | true/false → true/false | 38.111 → 38.599 | 1.287 s |
| 2 跨季，`N` | 89000104 → 89000201 | 19，0 | true/false → true/false | 18.084 → 19.147 | 1.982 s |
| 3 沒有片尾時間 | 95001000 → 95001001 | 9，0 | true/false → true/false | 28.708 → 29.193 | 1.352 s |
| 4 選集面板選第 3 集 | 89000101 → 89000103 | 12，0 | true/false → true/false | 18.034 → 18.516 | 2.273 s |
| 5a 慢啟播（`start-delay=5`） | 89000101 → 89000102 | 11，0 | true/false → true/false | 18.040 → 23.582 | 6.342 s |
| 5b 慢載入下一季（`--fake-delay-ms 5000`） | 89000104 → 89000201 | 12，0 | true/false → true/false | 45.077 → 50.617 | 6.262 s |
| 6 觀看片尾（`W`） | 沒有換集 | 沒有轉場 | — | — | — |
| 7 啟播失敗後重試 | 89000101 → 89000102 | 21，0 | true/false → true/false | 18.029 → 22.490 | 5.955 s |
| 7b 啟播失敗後返回 | — | 6，0 | — | — | `back via=Enter` |
| 8 轉場中按 `Esc` | — | 5，0 | — | — | `back via=Esc` |
| 9 連播確認，第 1～3 次 | 89000101 → 102 → 103 → 104 | 3、3、3，0 | 3 次都是 false/false → false/false | 3 次都是 released 在前 | 1.159、1.133、1.169 s |

- 焦點：這次 11 種情況的開始都是 `focused=false`，結束也是 `false`。main 驗收時大多是 `true`。這次無頭顯示上同時有其他測試的視窗，焦點在其他視窗。焦點在轉場前後沒有改變，所以判定 PASS。
- 5a、5b 扣掉注入的 5 秒後是 1.342 s 與 1.262 s，在 10 秒上限內。
- 情況 1 的前 8 張截圖（36.6～38.0 秒）在轉場開始（38.111 秒）以前，畫面是播放中的影片，不算轉場畫面。

### 沒有重測的項目

- X11 換集後離開全螢幕時的視窗位置：無頭顯示是 Wayland（KWin），不能測。和 main 驗收相同。
- `docs/usage.md` 的舊說明：main 驗收時第 477、478 行和新行為不同。`526e24b` 的第 477、478 行已改成新行為（「先結束目前這一集並釋放授權」「視窗與全螢幕狀態不變，不回到詳細頁」）。`git diff fcd15ac 526e24b -- docs/usage.md`：23 行。
- clippy、regress：qa-2 的 rc regress：`summary pass=16 diff=0`，`load_max=35.45 lowload=1`（`--max 99 --hold 1`，`--base` 是 platform 的 m187 結果）

### 原始資料

- qa-2 scratchpad 的 `D2/nt/`（`all.sh`、`cases.sh`、`run.sh`、`check.py`、`check.txt`、`out/`）、`D2/nt.txt`。

### 帳號實測（qa，Netflix）

- **租約：** lead 發的 Netflix 主租約 `RC-v0.4.0`（00:50～01:27）。播放經 `tools/nflease.py run --` 與主 tree 的 `tools/headless.sh`，設 `OMNIPLAY_NO_AUDIO=1`。
- **日期：** 2026-12-17 01:17～01:26
- **片子：** 影集 81474718（2 季，第 1 季 12 集）。不在「繼續觀看」排（40 張）內，照 lead 的條件選。
- **方法：** `browse` 搜尋片名，開詳細頁，用方向鍵選集，按 `Enter` 播放。播放後用 `tap` 點進度列，跳到片尾位置前約 20 秒，等倒數自動換集。新集播放約 30 秒後按 `Q`。視窗模式（沒有按 `F`）。

| 項目 | 判定 | 證據 |
|---|---|---|
| 連續 2 集（n4） | PASS | 81474720（第 1 季第 1 集）跳到 1304.5 秒。`countdown start pos=1324.032 credits=1324 secs=5`，5 秒後 `play episode=2 via=countdown`。新集是 81474721（第 1 季第 2 集） |
| 跨季（n5） | PASS | 用下鍵 11 次選 81474731（第 1 季第 12 集），跳到 1305.4 秒。`countdown start pos=1325.033 credits=1325`，5 秒後 `play season=第 2 季 episode=1 via=countdown`。先讀第 2 季集清單（`episodes ready ms=525 season=2 count=25`），再播 81747872（第 2 季第 1 集） |
| 換集中不畫詳細頁 | PASS | n4 轉場 5 格、n5 轉場 7 格，每格與 `end` 行都是 `details_draws=0 list_draws=0` |
| license 順序 | PASS | n4：`license released`，`play end ... via=next license released`（t=70.541），之後 `license request id=81474721`（t=71.172）。n5：`play end ... via=next license released`（t=83.020），之後 `license request id=81747872`（t=84.468） |
| 視窗與焦點不變 | PASS | 2 次轉場的開始與結束都是 `fullscreen=false focused=true` |
| 開始到新集播放 | PASS | n4：`ms=630`。n5：`ms=1448`（含讀第 2 季集清單）。都在 10 秒上限內 |
| 結束 | PASS | n4、n5 都是 `license ok` 2 次，2 次都有 `license released`。按 `Q` 回到詳細頁（`play end ... via=Q license released`），結束碼 0 |

- 全螢幕的轉場只在 `--fake` 測（上方情況 1～5b）。真實影集只測視窗模式。
- log 檢查：cookie、token、MSL 字串 0 筆，帶 query 的網址 0 筆，32 字元十六進位 0 筆。
- 原始資料：qa scratchpad 的 `rc040/s1/`（本機，不 commit）。
