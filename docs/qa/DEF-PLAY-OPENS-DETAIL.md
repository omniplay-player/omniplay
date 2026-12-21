# qa 報告：DEF-PLAY-OPENS-DETAIL

- **Issue：** #402（PR #403）
- **合併 commit：** `0adb5188`（0.6.0）。執行檔：用 `git archive` 取出後 build，31408736 bytes，和 platform 的報告相同。
- **日期：** 2026-12-20
- **方式：** issue #402 的驗收與 `docs/triage/DEF-PLAY-OPENS-DETAIL.md` 第 4 節。`browse --fake` 10 次，Netflix 帳號 2 次。另照 lead 的指示，確認播完回首頁時展開卡片的狀態（review #401 N3）。
- **執行環境（假資料）：** 每次用新的暫時 `HOME` 與 5 個 `XDG_*`。開視窗的指令加主 tree 的 `tools/headless.sh`，視窗 1280x720。設 `OMNIPLAY_NO_AUDIO=1` 與 `NFVIEW_UI_LAYOUT=1`。假資料取自 `0adb5188`（`tests/fixtures/browse`，每個請求 500 ms）。只用假資料與公開測試內容，沒有送服務的請求。
- **腳本：** t=1 選設定檔。t=3 滑鼠移到第 0 排第 1 張（影集 81145）的 `398,550`，卡片展開。▶ 是 `260,589`，圖是 `398,450`，資訊區是 `398,660`。主打片是電影 81005。播放中在 t=12 按 `Esc`，t=13 截圖。
- **截圖的量法：** 「非底色」是任一色版 > 8 的像素，「色差」是非底色像素的最大色版減最小色版的最大值。截圖只在 qa scratchpad，判讀後刪除。

## 結果：PASS（主打區「播放」的 Netflix 播放待補）

- 假資料的 10 次與 Netflix 的卡片 ▶ 都符合。
- Netflix 的主打區「播放」：直接播放的流程符合，但主打片在服務端不能播放（E100），影片沒有播出來。舊的路徑也一樣失敗。

### 假資料（10 次）

| 次 | 入口 | log（摘要） | 按下後約 300 ms 的截圖 | 結束後 |
|---|---|---|---|---|
| pa | 卡片 ▶（`tap`） | `loading show kind=play`、`card play id=81145`、`play direct load`，都在 4.547。`play request id=95145000 title=81145 direct=true`（5.581） | 只有轉圈圖示：非底色 720 像素，範圍 612,337..667,387，色差 0 | `page=home back from play id=81145 top=0`、`focus row=0 col=0`。t=13 的截圖：首頁，卡片仍展開 |
| pk | 卡片 ▶（`Tab` 再 `Enter`） | `card focus id=81145 button=play`，`Enter` 的同 1 格 `loading show`、`card play`。`direct=true` | 同上：722 像素，色差 0 | 同 pa |
| pp | 卡片的圖（`tap`） | `loading show`、`card picture id=81145`，同 1 格。`direct=true` | 同上：723 像素，色差 0 | 同 pa |
| pu | 主打區「播放」（`↑` 再 `Enter`） | `focus billboard=play`，`Enter` 的同 1 格 `loading show`、`billboard play id=81005`。`play request id=81005 title=81005 direct=true` | 同上：719 像素，色差 0 | `page=home back from play id=81005 top=0`，`focus row=0 col=0` |
| pi | 卡片的資訊區 | `card close ... via=click`、`page=details open id=81145 kind=show` | 詳細頁 | 照舊開詳細頁 |
| pg | 詳細頁上方的圖（`640,200`） | `details picture id=81145`、`play request id=95145000 title=81145`（和 pa 的集 id 相同） | 只有轉圈圖示：723 像素，色差 0 | `page=details back from play`（從詳細頁開始，照舊） |
| pe | 卡片 ▶，讀取中按 `Esc`（按下後 266 ms） | `loading hide reason=cancel t=4.812`、`play direct cancel id=81145` | 首頁，卡片仍展開 | 沒有 `play request` 與 `license request` |
| pe2 | 卡片 ▶，`start-delay=3`，開始中按 `Esc`（按下後 2.27 秒），再點 ▶ | `play request ... direct=true`（5.570）後，`loading hide reason=cancel t=6.803`、`page=home back from play`。8.536 再點 ▶：`card play`，`direct=true` | 首頁，卡片仍展開 | 整次 `license request` 1 次、`license released` 1 次 |
| pf | 卡片 ▶，`start-fail` | `loading hide reason=error t=5.599`、`play error ... (測試注入的啟動失敗。)`、`page=home back from play` | 首頁，卡片仍展開。「無法播放：」訊息的左半部被展開的卡片蓋住 | 沒有 `license request` |
| ph | 卡片 ▶，`--fake-fail details:4:60` | `loading hide reason=error t=5.076`、`error page=details retry`、`page=details open id=81145 (direct play failed)` | 詳細頁的錯誤畫面 | `Esc` 回到首頁 |

- 10 次的結束碼都是 0，`panic` 0 行，`unknown action` 0 行。
- 直接播放的 pa、pk、pp、pu、pe、pe2、pf：`page=details open` 0 行，`page=details back from play` 0 行。
- 有播放的 pa、pk、pp、pu、pe2、pg：`license request` 各 1 次，`license released` 各 1 次。
- `loading show` 都和入口的 log 在同 1 格，包含等詳細資料與集數的那一段（約 1 秒）。

### 播完回首頁時展開卡片的狀態（review #401 N3）

- 假資料：pa、pk、pp 播完回首頁、pe 與 pe2 取消、pf 開始失敗後，截圖的卡片都仍是展開的，焦點 `row=0 col=0`。回首頁時沒有 `card open start` 與 `card close` 行（卡片沒有重新展開，也沒有收回）。
- pe2：取消後滑鼠沒動，再點同 1 個 ▶ 位置，馬上是 `card play`（不用等卡片重新展開）。
- Netflix 第 1 次：播完回首頁 1.6 秒後滑鼠移開，log 有 `card close row=0 col=1 ... via=leave`。回首頁時卡片是展開的。

### Netflix

- **租約：** DEF-PLAY-OPENS-DETAIL（lead 發，到 22:55）。22:41 歸還。
- **方式：** 用 `tools/nflease.py run` 開 `browse` 3 次，每次之間等 300 秒。不截圖。

| 次 | 入口 | log（摘要） | 結果 |
|---|---|---|---|
| n1 | 第 1 排第 2 張（影集）展開後點 ▶ | 5.538 同 1 格：`loading show kind=play`、`card play`、`play direct load ... kind=show`。`play pick season=1 episode=5 ... resume=true`，`play request ... direct=true`（6.121），`play start position ... start_s=8 (bookmark)`，`first frame` 後 `loading hide reason=frame` | PASS。播放 22 秒後 `Esc`：`license released`、`page=home back from play ... top=0`、`focus row=0 col=0`。`page=details open` 0 行 |
| n2 | 主打區「播放」（`↑` 再 `Enter`） | 8.000 同 1 格：`focus billboard=play` 後 `loading show kind=play`、`billboard play`、`play direct load ... kind=movie`。`play request ... direct=true`（8.203）。服務回 `NON_PLAYABLE_ENTITY_TYPE`（`displayCode` E100，「這部影片尚無法即時觀賞。」），`loading hide reason=error`（9.285） | 直接播放的流程符合：`page=details open` 0 行，失敗後 `page=home back from play ... top=0`。影片沒有播出來，原因在主打片（見下面 n3） |
| n3 | 主打區「更多資訊」開詳細頁，再按播放鍵（舊的路徑，對照用） | `page=details open id=<同 1 部> kind=movie`，`play request`，服務回同樣的 `NON_PLAYABLE_ENTITY_TYPE` | 舊的路徑也失敗。所以 n2 的失敗不是這次的改動造成的 |

- 3 次的 `license request`：n1 1 次（`license released` 1 次），n2、n3 0 次。`E123`、`Quota`、`LEASE WARN` 0 行，`panic` 0 行，結束碼都是 0。
- n1 的開始位置：第 5 集 8 秒（bookmark）。卡片展開時（4.938）log 是 `progress=false episode=false`，目前集的資料在 4.988 才回來。卡片上的集與進度沒有截圖確認 **[不確定]**。n2 再展開同 1 張卡片時是 `progress=true episode=true`。
- 主打區的「播放」：這天的主打片在服務端不能播放（E100）。用主打區「播放」播出影片的確認，要等主打片可以播放時再做 1 次。

## 其他

- 主打片不能播放時，主打區仍顯示「播放」鍵，按了才出現錯誤。網頁版這種片的主打區顯示什麼 **[待觀察]**。要不要處理由 lead 決定。

- ph 的 log 寫 `billboard play dropped id=81145: details failed`，但入口是卡片 ▶。log 的字樣和入口不同，動作正確。
- pf：開始失敗時，展開的卡片蓋住「無法播放：」訊息的左半部。platform 的報告也記了這點，PR 沒有改圖層順序。
- Netflix 第 1 次的片有第 5 集 8 秒的進度。來源 **[不確定]**：可能是 NF-OBS-1220 第 52 項網頁版的實點。

## 原始資料

- qa scratchpad 的 `pd/run.sh`、`pd/bl.sh` 與各次的 log（本機，沒有 commit）。

## v0.6.0-rc.1 重測

- **版本：** v0.6.0-rc.1（`ac350aa67`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `cfbbd0cc7c7c384a`）
- **判定：** PASS（不用帳號的範圍，帳號實測另記）
- **日期：** 2026-12-21 10:35
- **執行環境：** 每次用新的暫時 `HOME` 與 5 個 `XDG_*`。主 tree 的 `tools/headless.sh`，視窗 1280x720。設 `OMNIPLAY_NO_AUDIO=1`、`NFVIEW_UI_LAYOUT=1`。假資料是 `ac350aa67` 的 `tests/fixtures/browse`（每個請求 500 ms）與公開測試內容。負載：load average 27～41（其他 qa 助手同時在跑）。
- **腳本：** pa：`1:key=enter;3:hover=398,550;4.5:tap=260,589`。4.8 與 13 截圖。12 按 `Esc`，14 按 `Q`。pu：`1:key=enter;3:key=arrowup;4:key=enter`，4.3 截圖，12 按 `Esc`，13 按 `Q`。

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| pa：卡片 ▶ 直接播放 | PASS | `loading show kind=play t=4.543`、`card play id=81145`、`play direct load id=81145 kind=show` 同 1 格。`t=5.577 play request id=95145000 title=81145 direct=true` |
| pa：按下後約 300 ms 的畫面 | PASS | 4.852 的截圖：非底色 722 像素，範圍 612,339..667,387，色差 0（只有轉圈圖示） |
| pa：結束後回首頁 | PASS | `t=12.010 play end id=95145000 via=Esc license released`、`page=home back from play id=81145 top=0`、`focus row=0 col=0`。13.039 的截圖：卡片仍展開（底色 `(24,24,24)` 51344 像素，外框 227,554～567,719） |
| pu：主打區「播放」直接播放 | PASS | `t=3.000 focus billboard=play`。`loading show kind=play t=4.000`、`billboard play id=81005`、`play direct load id=81005 kind=movie` 同 1 格。`t=4.511 play request id=81005 title=81005 direct=true` |
| pu：按下後約 300 ms 的畫面 | PASS | 4.353 的截圖：非底色 721 像素，範圍 612,332..667,382，色差 0 |
| pu：結束後回首頁 | PASS | `t=12.044 play end id=81005 via=Esc license released`、`page=home back from play id=81005 top=0` |
| 不開詳細頁 | PASS | pa、pu 的 `page=details open` 0 行，`page=details back from play` 0 行 |
| license | PASS | pa、pu 的 `license request` 各 1 次，`license released` 各 1 次 |
| pk、pp、pi、pg、pe、pe2、pf、ph | 引用 main | main 報告都是 PASS，這次沒有重做。圖片點選的直接播放另見 DEF-DIALOG-SPEED 重測的 ds3（`card picture id=81145`） |
| Netflix | 帳號實測 | 帳號實測：見本節的「Netflix 帳號確認」 |
| 單元測試 | PASS | 引用 rc 的 `cargo test`（`docs/releases/v0.6.0-rc.1.log`）：`browse::tests::direct_play_card_show ... ok`、`direct_play_picture_and_next ... ok`、`direct_play_cancel_and_failed ... ok`、`direct_play_loading_screen_and_esc ... ok`、`browse_details::tests::picture_plays ... ok` |
| log | PASS | 2 次的結束碼都是 0，`panic` 0 行，`unknown action` 0 行 |

- log 的 `page=details ready` 是直接播放讀取詳細資料的行，不是開詳細頁。
- 截圖判讀後已刪除。

### Netflix 帳號確認（2026-12-21，租約 RC-v0.6.0-NF）

- **依據：** `handoff/RC-v0.6.0-pm.md` 第 3 節。lead 發的租約，10:30 歸還。
- **方式：** `tools/nflease.py run` 開 rc.1 的 `browse` 1 次（10:29:03～10:29:46）。加主 tree 的 `tools/headless.sh`，聲音送到它的無聲裝置。設 `NFVIEW_AUDIO_STATS=1` 與 `NFVIEW_UI_LAYOUT=1`。不截圖。
- **腳本：** t=8 滑鼠移到第 0 排第 1 張，t=9.5 點卡片的 ▶，t=22 按 `→`（跳轉 1 次），t=34 按 `Esc`。
- **使用者的程序：** 開始前看使用者 browse 的 log，在 Netflix 首頁，沒有播放。

| 項目 | 結果 | log |
|---|---|---|
| 首頁的 Pinot | PASS | `[catalog] pinot cache: read from models.graphql assignment`，`section=netflix ready title=Netflix rows=20`。`pinot failed` 0 行，`pinot errors` 0 行 |
| 卡片 ▶ 直接播放 | PASS | `card play id=81739044`、`play direct load ... kind=show`、`play pick season=1 episode=6 id=81739063 resume=true`、`play request ... direct=true`、`play start position ... start_s=2282 (bookmark)`、`loading hide reason=frame`。`page=details open` 0 行 |
| 預設音軌 | PASS | `[nfsource] audio default lang=ko index=0 native=yes`。stats `track=韓語 [原始]` |
| 跳轉 | PASS | `seek via=right target=2299.867 from=2289.867`，`seek lowres=on generation 2`，`seek first frame ... after 343 ms`，`seek lowres end generation 2: back to 1920x1080 ... 698.0 ms after the seek` |
| 結束與 license | PASS | t=34.462 `play end id=81739063 via=Esc license released ... release_ms=447`，`page=home back from play id=81739044 top=0`。`license request` 1 次。`E123`、`Quota`、`LEASE WARN` 0 行，`panic` 0 行，結束碼 0 |
| 主打區 | 未驗證 | `billboard service=netflix id=83143797`（可以播放的電影）。主打區是季或還沒上線的情況沒有遇到，`[catalog] billboard:` 0 行 |
