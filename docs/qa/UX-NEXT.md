# qa 報告：UX-NEXT

- **Issue／PR：** issue #158，PR #160（合併 commit `c029c92`）
- **版本：** 改前 `d0a0ea6`（合併 commit 的第 1 個 parent），改後 `c029c92`。2 版都用 `git archive` 取出，各自 build。不是 rc。
- **日期：** 2026-12-15
- **執行環境：** 每次執行用新的暫時 `HOME` 與 `XDG_*`，設 `OMNIPLAY_NO_AUDIO=1` 與 `NFVIEW_UI_LAYOUT=1`。開視窗的指令都加主 tree 的 `tools/headless.sh` 字首。只用 `browse --fake tests/fixtures/browse`，內容是 Sintel。沒有播放 Netflix 或 Disney+。
- **測試影集：** `titles-ux-next.json` 的「接力測試影集」（id 89001）。2 季，每季 4 集，片尾位置都在第 20 秒。用搜尋「接力」開啟。
- **結論：** PASS（REQ-UX-023、031、032、033、050、051 與 issue 的補充 1～5）。

## 結果

所有實測只用 `NFVIEW_UI_SCRIPT` 的按鍵（`key=`、`text=`）。時間是 browse 的時間（秒）。

| 條件 | 結果 | 證據 |
|---|---|---|
| REQ-UX-023 選集面板 | PASS | 全螢幕播放第 1 集，按 `e`：`panel open via=key season=第 1 季 episodes=1,2,3,4 current=1`。截圖的面板有 4 集的集數、集名、長度，第 1 集標「（播放中）」。下移再按 `Enter`：`play episode=2 via=panel-key`，0.46 秒後開始播放第 2 集。第 2 季也做 1 次，選第 4 集，0.49 秒後開始播放 |
| REQ-UX-023 視窗模式 | PASS | 第 2 集按 `e` 開面板（`current=2`），截圖 1280×720。按 `Esc`：`panel closed via=key` |
| REQ-UX-031 倒數 | PASS | 不操作。播放位置 20.016 秒（片尾位置 20）：`countdown start ... secs=5`。截圖有「觀看片尾（W）」與「下一集 3（Enter）」。5.0 秒後 `play episode=2 via=countdown`，0.50 秒後開始播放第 2 集 |
| REQ-UX-031 觀看片尾 | PASS | 第 3 集倒數中按 `w`：`countdown cancelled via=W (watch the credits)`，這集繼續播放。按左方向鍵往回 10 秒，再播到片尾位置：`countdown start pos=20.000`（倒數重新開始）。全螢幕截圖有倒數。按 `Enter`：`play episode=4 via=countdown-key` |
| REQ-UX-032 下一集 | PASS | 第 2 集按 `n`：`play episode=3 via=N`。第 1 季第 4 集按 `n`：`play season=第 2 季 episode=1 via=N`，第 2 季第 1 集（id 89000201）開始播放 |
| REQ-UX-033 詢問 | PASS | 手動開始第 1 集，之後不操作。第 2、3 集由倒數播放（`unattended=1`、`2`）。第 3 集播到片尾位置：`still watching? asked ... unattended=3 (paused; the next episode waits)`。截圖有「還在觀看嗎？」「已連續播放 3 集」「繼續播放」「返回」。到 200 秒結束時都沒有開始第 4 集 |
| REQ-UX-033 繼續播放 | PASS | 詢問時按 `Enter`：`answer=continue`，`play episode=4 via=still-watching unattended=0`。0.53 秒後開始播放第 4 集 |
| REQ-UX-033 返回 | PASS | 詢問時按 `f`（全螢幕截圖，詢問仍然顯示），按右方向鍵選「返回」，按 `Enter`：`answer=back`，`play end ... via=still-watching license released`，回到詳細頁 |
| REQ-UX-033 操作歸 0 | PASS | 第 2 集按空白鍵 2 次（暫停再播放）：`input seen (unattended count 1 -> 0)`。之後第 3 集（`unattended=0`）與第 4 集（`unattended=1`）都由倒數播放，沒有詢問 |
| 補充 2 換集的 license | PASS | 5 次執行共換集 15 次。每次 `play end ... license released` 都早於下一集的 `license request`。每集正好 release 1 次（qa 用程式逐行檢查） |
| 補充 3 最後一集 | PASS | 第 2 季第 4 集：`[ui] layout` 有 `episodes=`，沒有 `next=`。前面的集 2 個都有。過了片尾位置（播到 32 秒）沒有 `countdown start`。按 `n` 沒有動作。視窗模式與全螢幕都截圖 |
| 補充 3 電影 | PASS | 「海風少年 1」（`kind=movie`）：`[ui] layout` 沒有 `episodes=` 與 `next=`。按 `e`、`n` 沒有 `next:` 的 log。播放 30 秒，沒有倒數。視窗模式與全螢幕都截圖 |
| 換集時離開全螢幕 | PASS | 全螢幕從面板選第 2 集，第 2 集的截圖是 1280×720。全螢幕倒數按 `Enter`，第 4 集的截圖也是 1280×720 |
| REQ-UX-050 中性外觀 | PASS | 截圖的按鈕與面板只有文字（「選集」「下一集」「觀看片尾（W）」「下一集 N（Enter）」「還在觀看嗎？」）與原本的中性圖示 |
| REQ-UX-051 按鍵與文件 | PASS | 上面全部只用按鍵。`docs/usage.md`（`c029c92`）4.5 節說明功能。第 6 節有 `E`、`N`、選集面板、倒數（`Enter`、`W`）、詢問畫面的按鍵表。sttc lint：`0 finding(s)` |
| 補充 4 `browse --fake` | PASS | 首頁、詳細頁、播放 1 集、`a` 開面板、選字幕、返回。改前與改後的 log 比對（去掉時間欄位後排序）：51 行對 53 行。多 2 行：`[browse] license request id=95034000`、`[ui] next: input seen (unattended count 0 -> 0)`。其他相同 |
| 補充 4 regress | PASS | `--base` 用 UX-BAR（`35843f9`）qa 的結果。`35843f9` 到 `d0a0ea6` 沒有改 `src`、`tests`、`Cargo.*`。`summary pass=16 diff=0`，`load_max=3.53`，`lowload=1` |
| 補充 5 `cargo test` | PASS | 改後 lib 374 passed、0 failed、2 ignored（改前 366，見 UX-BAR 的報告）。新測試 `player_next::tests` 5 個、`browse::tests` 4 個都 ok。clippy 以 platform 的報告為準（exit 0），qa 沒有執行 |

## 說明

- `docs/usage.md` 4.5 節寫「連續 3 集都由倒數自動播放……第 3 集到片尾位置不倒數」。實際上第 1 集是手動開始的，由倒數播放的是第 2、3 集，詢問出現在第 3 集的片尾位置。這個行為符合 REQ-UX-033 的驗收（第 3 集結束後出現詢問）。文件的「3 集都由倒數自動播放」和行為不同，建議改成「連續播放 3 集」。
- 每次自動換集，log 有 1 行 `page=details ready`（播放時在背後重新開啟詳細頁）。不影響播放。
- 播放畫面的 `q` 是返回，不是結束程式（DEF-PLAY-BACK）。所以第 2 步的 3 次執行在播放畫面按 `q` 後，到 `timeout` 才結束（exit 124）。log 都有 `license released`。
- 「觀看片尾」後播到這集結束、回到詳細頁：每集長 888 秒，qa 沒有播完。只確認取消倒數後繼續播放。

## 沒有驗證的項目

- 用真實帳號的影集換集：issue 限定只用 `--fake`。

## 原始資料

- scratchpad 的 `unx.sh`（build、`cargo test`、探測）、`unx2.sh`（A、B、M、改前改後比對、regress）、`unx3.sh`（C、D、E）。
- log 與截圖：scratchpad 的 `unx/`。

## v0.4.0-rc.1 重測

- **版本：** v0.4.0-rc.1（`526e24b`）
- **執行檔：** `~/.local/bin/omniplay-rc`（`/home/foxdie/.local/opt/omniplay/v0.4.0-rc.1/omniplay`，sha256 開頭 `7948add908d8798e`）
- **判定：** PASS（不用帳號的範圍）
- **日期：** 2026-12-17 00:32～00:48
- **執行環境：** 每次執行用新的暫時 `HOME` 與 `XDG_*`，設 `OMNIPLAY_NO_AUDIO=1` 與 `NFVIEW_UI_LAYOUT=1`。設定檔預先選好假資料的第 1 個設定檔（跳過選擇畫面）。開視窗的指令都加主 tree 的 `tools/headless.sh`。只用 `browse --fake`（取自 `526e24b`），內容是 Sintel。只用按鍵。load 約 19～34。

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| REQ-UX-023 選集面板 | PASS | 全螢幕播放第 1 集，按 `e`：`panel open via=key season=第 1 季 episodes=1,2,3,4 current=1`。下移再按 `Enter`：`play episode=2 via=panel-key`，`playing id=89000102 ... start_ms=486`。第 2 季也做 1 次：`season=第 2 季 ... current=1`，選第 4 集，`start_ms=431` |
| REQ-UX-023 視窗模式 | PASS | 第 2 季第 1 集在視窗模式開面板，截圖 1280×720。第 2 集按 `Esc`：`panel closed via=key` |
| REQ-UX-031 倒數 | PASS | 不操作。播放位置 20.001 秒：`countdown start pos=20.001 credits=20 secs=5`。5.001 秒後 `play episode=2 via=countdown unattended=1`，`start_ms=482` |
| REQ-UX-031 觀看片尾 | PASS | 第 3 集倒數中按 `w`：`countdown cancelled via=W (watch the credits)`。按左方向鍵往回 10 秒，再到片尾位置：`countdown start pos=20.001`。按 `Enter`：`play episode=4 via=countdown-key` |
| REQ-UX-032 下一集 | PASS | 第 2 集按 `n`：`play episode=3 via=N`。第 1 季第 4 集按 `n`：`play season=第 2 季 episode=1 via=N`，`playing id=89000201` |
| REQ-UX-033 詢問 | PASS | 第 2、3 集由倒數播放（`unattended=1`、`2`）。第 3 集到片尾位置：`still watching? asked pos=20.001 credits=20 unattended=3 (paused; the next episode waits)`。截圖有「還在觀看嗎？」「已連續播放 3 集」「繼續播放」「返回」。到 200 秒結束都沒有播放第 4 集 |
| REQ-UX-033 繼續播放 | PASS | 按 `Enter`：`answer=continue`，`play episode=4 via=still-watching unattended=0`，`start_ms=982` |
| REQ-UX-033 返回 | PASS | 按 `f`，截圖 1920×1080，詢問仍然顯示。右方向鍵、`Enter`：`answer=back`，`play end id=89000103 via=still-watching license released`，回到詳細頁（截圖 1280×720） |
| REQ-UX-033 操作歸 0 | PASS | 第 2 集按空白鍵 2 次：`input seen (unattended count 1 -> 0)`。第 3 集 `unattended=0`、第 4 集 `unattended=1`，都由倒數播放，沒有詢問 |
| 補充 2 換集的 license | PASS | 5 次執行共換集 15 次（`via=next`）。每次 `license released` 都早於下一集的 `license request`。每集正好 release 1 次（程式逐行檢查，0 個例外） |
| 補充 3 最後一集 | PASS | 第 2 季第 4 集：控制列顯示的 5 行 `[ui] layout` 都有 `episodes=`，沒有 `next=`。過了片尾位置（20 秒），這集播了 28.56 秒，沒有 `countdown start`。第 96 秒按 `n`，沒有 `next: play` |
| 補充 3 電影 | PASS | 「海風少年 1」（`kind=movie`）：`[ui] layout` 7 行，0 行有 `episodes=` 或 `next=`。按 `e`、`n` 沒有 `next:` 的 log。播放 30 秒，沒有倒數 |
| 換集時的視窗狀態 | PASS（依 REQ-UX-035） | main 驗收時換集會離開全螢幕。DEF-UX-NEXT-TRANSITION（REQ-UX-035）改成換集時保持原狀態。rc 的 log：全螢幕換集 2 次都是 `back via=next fullscreen=true (kept)`，視窗模式 3 次都是 `fullscreen=false (kept)`。和 REQ-UX-035 相同 |
| REQ-UX-050 中性外觀 | PASS | 截圖的按鈕與面板只有文字（「選集」「下一集」「還在觀看嗎？」「繼續播放」「返回」）與中性圖示 |
| REQ-UX-051 文件 | PASS | `git diff c029c92 526e24b -- docs/usage.md`：484 行（之後的任務加的段落）。`526e24b` 的快捷鍵表有 `E`（第 829 行）、`N`（第 830 行）、`W`（第 845 行）。sttc lint：`0 finding(s)` |
| 補充 4 `browse --fake` | PASS | 首頁、詳細頁、播放 1 集、`a` 開面板、選字幕、返回。exit 0，75 行。`menu panel open`、`subtitles=nl via=menu-key`、`play end ... via=Esc license released` 都有 |
| 補充 4 regress | — | qa-2 的 rc regress：`summary pass=16 diff=0`，`load_max=35.45 lowload=1`（`--max 99 --hold 1`，`--base` 是 platform 的 m187 結果） |
| 補充 5 `cargo test` | — | rc 的 `cargo test --release --locked`（platform，`docs/releases/v0.4.0-rc.1.log`，`526e24b`）：lib 587 passed，0 failed，4 ignored。omniplay bin 19 passed。rc 沒有跑 clippy，clippy 以合併時 platform 的結果為準 |

- A、B、M 3 次在播放畫面按 `q`（返回，不是結束），到 `timeout` 才結束（exit 124）。和 main 驗收相同。log 都有 `license released`。
- 執行 A 的第 137 秒有 1 行 `input seen (unattended count 2 -> 0)`。腳本在這段時間沒有送按鍵。無頭顯示上有其他測試的視窗，判定是游標事件。這行在詢問出現以後，不影響判定。
- `docs/usage.md` 第 471 行仍是「連續 3 集都由倒數自動播放」。main 驗收的建議（改成「連續播放 3 集」）還沒有改。
- REQ-MSV-061 的 2 個搜尋式：7 個 log，0 個檔案。

### 沒有重測的項目

- 用真實帳號的影集換集：main 驗收也沒有做（issue 限定 `--fake`）。真實影集的換集在 DEF-UX-NEXT-TRANSITION 的帳號實測。

### 原始資料

- qa-2 scratchpad 的 `D2/uxnext.sh`、`D2/uxnext.txt`、`D2/uxnext/`。
