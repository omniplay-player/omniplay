# qa 報告：UX-DETAIL-KEYNAV

- **Issue：** #436（PR #438）。REQ-UX-085。
- **合併 commit：** `96fc1f2a`（0.8.0）。
- **執行檔：** main `53397454` 用 `git archive` 取出後 build，31974048 bytes。`53397454` 包含本任務。之後的合併只改 DSN 與 Windows 的程式碼。platform 的執行檔是 31974032 bytes。差 16 bytes 的原因：archive 沒有 `.git`，`--version` 印 `(unknown)`。
- **日期：** 2026-12-22
- **方式：** REQ-UX-085 驗收 (1)～(7)，REQ-UX-079 驗收 (4) 與 REQ-UX-083 驗收 (3) 的按鍵結果。`browse --fake <fixtures> --fake-delay-ms 0` 11 次。`NFVIEW_UI_SCRIPT` 只送按鍵與 `shot=`。
- **執行環境：** 視窗 1280x720（`OMNIPLAY_WINDOW_SIZE`，11 次的 log 都是 `window inner=1280x720`）。每次用新的暫時 `HOME` 與 `XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME`、`XDG_STATE_HOME`，跑完刪除。開視窗的指令加主 tree 的 `tools/headless.sh`。設 `OMNIPLAY_NO_AUDIO=1` 與 `NFVIEW_UI_LAYOUT=1`。假資料取自 `53397454` 的 `tests/fixtures/browse`。選集卡片的直接播放用假目錄的公開測試內容（Sintel）。
- **開詳細頁：** 選設定檔，搜尋「鍵盤測試」，按 `Enter` 2 次。第 1 個結果是 89851。第 2、3 個結果先按 `→` 1 次、2 次（`2:key=enter;4:key=slash;5:text=鍵盤測試;7:key=enter;7.3:key=arrowright;8:key=enter`）。log 的 `page=details open id=` 確認開的片。
- **截圖：** 只在 qa scratchpad，判讀後刪除。
- **11 次的結束碼都是 0。** `panic`、`unknown action` 與 `script: bad` 都是 0 行。

| 次 | 片 | 按鍵 |
|---|---|---|
| t1 | 89851（2 季，5 位演員，2 個預告，7 部類似影片） | `Tab` 8 次 |
| t2 | 89852（1 季，1 個預告，3 部類似影片） | `Tab` 5 次 |
| t3 | 89853（電影，1 個預告，系列 7 部，7 部類似影片） | `Tab` 6 次 |
| g | 89851 | `Tab` 6 次，`→` 3 次，`↓` 2 次，截圖，`↓`，`↑`，截圖 |
| e1 | 89851 | `Tab` 6 次，`→`，`Enter`，`Esc`，截圖 |
| e2 | 89853 | `Tab` 3 次，`→`，`Enter`（播放 8 秒），`Esc`，截圖 |
| m | 89851 | `Tab` 3 次，`Enter`，截圖，`↓`，`Enter`，截圖，`Enter`，`Esc`，截圖，`←`，`Enter`，`Tab` |
| r3 | 89851 | `↓`，`→`，`Enter`（播放 6 秒），`Esc`，`Esc`，重開，`Esc` |
| r9a | 89853 | `→` 2 次 |
| r9b | 89852 | `→` 2 次 |
| r9c | 89851 | `→`，`Tab` 2 次 |

## 結果：PASS

- 驗收 1（REQ-UX-085 (1)～(7)）：全部 PASS。
- 驗收 2（REQ-UX-079、083 的按鍵）：PASS。沒有用合併前的執行檔比對。判定依 REQ 的驗收文字與既有單元測試。
- 驗收 3（不新增服務請求）：PASS。

## 驗收 1：REQ-UX-085

| 條件 | log 或截圖 | 結果 |
|---|---|---|
| (1) 2 季的影集 | t1：`details focus=mylist`、`more`、`season`、`trailer`、`trailer index=1`、`similar index=0`、`play`、`mylist`。進入卡片區塊是 `index=0`，下 1 次 `Tab` 回到 `play`，不逐張移動 | PASS |
| (1) 1 季的影集 | t2：`details focus=mylist`、`trailer`、`similar index=0`、`play`、`mylist`。沒有 `season`。演員不超過 3 位，沒有 `more` | PASS |
| (1) 電影 | t3：`details focus=mylist`、`trailer`、`collection index=0`、`similar index=0`、`play`、`mylist`。預告之後是選集，再來是類似影片 | PASS |
| (2) 卡片格 | g：`t=11.501 details focus=similar index=0`。`→`：`index=1`、`index=2`。第 3 次 `→`（`t=13.501`）沒有 log，焦點不動。`↓`：`index=5`。`↓`：`index=6`。第 3 次 `↓`（`t=16.000`）沒有 log。`↑`：`index=3` | PASS |
| (2) 不換集、不換季 | g：`t=11.501` 到 `t=18.002` 之間沒有 `focus page=details episode=` 與 `season index=` | PASS |
| (3) 類似影片卡片 `Enter` | e1：`details focus=similar index=1`，`Enter` 後 `page=details open id=89712 kind=movie`。89712 是 89851 的第 2 部類似影片。`Esc` 後 `page=details resume id=89851`、`details focus=similar index=1` | PASS |
| (3) 選集卡片 `Enter` | e2：`details focus=collection index=1`，`Enter` 後 `[ui] loading show kind=play`、`page=details collection play index=1 id=89812`、`play request id=89812 title=89812 direct=true`。89812 是系列的第 2 部。log 沒有 `page=details open id=89812`。`first frame` 後播放 5 秒，`frames: shown=124 dropped=0` | PASS |
| (3) 播放結束後回詳細頁 | e2：`play end id=89812 via=Esc license released`、`page=details resume id=89853`、`details focus=collection index=1`。截圖：選集第 2 張卡片有白框 | PASS |
| (4) 開啟季選單 | m：`t=10.600 details focus=season`，`Enter` 後 `t=11.501 details season menu open`。截圖：清單列出「第 1 季」「第 2 季」，「第 1 季」有選取底色，季選單按鈕有白框 | PASS |
| (4) 換季 | m：`↓`、`Enter` 後 `t=13.001 details season menu close`、`season index=1 number=2`，`t=13.014 page=episodes ready ms=12 season=2 count=3`（13 ms）。截圖：按鈕是「第 2 季」，集是「鍵盤測試 2-1」。焦點沒有新的 `details focus=` 行，`ring_at=season:865,494,204,36:2` 不變 | PASS |
| (4) `Esc` 只關清單 | m：`t=15.000 details season menu open`，`t=16.000 details season menu close`。之後沒有 `season index=`。截圖：詳細頁仍開著，仍是第 2 季。`page=search back` 在 `t=21.000` 的 `Esc` 才出現 | PASS |
| (4) 季選單的 `←` `→` | m：選單關閉時按 `←`，`t=18.001 season index=0 number=1`，`page=episodes ready ... season=1` | PASS |
| (4) 清單開著時 `Tab` | m：`t=19.501 details season menu close`、`details focus=trailer`（設計文件第 1 節） | PASS |
| (5) 捲到最後 1 張卡片 | g：`t=14.500 details focus=similar index=6`、`details reveal top=13`。`page off` 從 1496 變到 1768。最後的 `ring_at=similar:212,371,278,296:4`，下緣 667，在面板（`panel=182,112,917,608`，下緣 720）內。`t=15.502` 截圖：「類似目標七」整張卡片在畫面內，有白框 | PASS |
| (5) 季選單 | t1、m：`details focus=season` 後 `details reveal top=1`。開清單時 `details reveal top=2`，按鈕從 y=630 捲到 y=494。截圖：按鈕與清單都在畫面內 | PASS |
| (6) 焦點框 | 卡片：`ring_at=similar:212,371,278,296:4`、`collection` 同格式。卡片是 `card=274x292`，框貼著卡片，圓角 4。季選單：`ring_at=season:...:2`，圓角 2。截圖的框是白色。滑鼠的停留與點選沒有實測，見「未驗證」 | PASS（鍵盤部分） |
| (7) log 格式 | `details focus=season`、`details focus=collection index=<N>`、`details focus=similar index=<N>`（N 從 0）、`details season menu open`、`details season menu close`、`season index=<N> number=<M>` 都出現。這些行沒有片名 | PASS |
| (7) `docs/usage.md` | 詳細頁的按鍵表：`Enter` 列有季選單、類似影片卡片、選集卡片。`↑` `↓` 列有卡片與季選單開啟時的動作。`←` `→` 列有卡片。`Esc` 列有「季選單開啟時，只關閉季選單，不換季」。下方另有「卡片與季選單的按鍵」說明 | PASS |

## 驗收 2：既有按鍵不退步

| 條件 | log | 結果 |
|---|---|---|
| REQ-UX-083 (3) | r3：`↓` 後 `focus page=details episode=1`。`→` 後 `season index=1 number=2`、`page=episodes ready ... season=2 count=3`。`Enter` 後 `[ui] loading show kind=play`、`play request id=89851201`。`Esc` 結束播放，回到詳細頁。再按 `Esc`：`page=search back`。重開詳細頁（`page=details open id=89851`），按 `Esc`：`page=search back` | PASS |
| REQ-UX-079 (4) 電影 | r9a：播放鍵按 `→`：`details focus=mylist`。再按 `→` 沒有 log。假服務的按鈕列只有播放鍵與我的清單（`buttons=play:...;mylist:...`），沒有評分，所以停在我的清單 | PASS |
| REQ-UX-079 (4) 1 季的影集 | r9b：播放鍵按 `→`：`details focus=mylist`。沒有 `season index=` | PASS |
| REQ-UX-079 (4) 2 季的影集 | r9c：播放鍵按 `→`：`season index=1 number=2`，沒有 `details focus=mylist`。改按 `Tab`：`details focus=mylist`、`details focus=more` | PASS |
| 單元測試 | `docs/test-reports/.merge-PR-438.log`：`button_row_keys`、`list_button_keys`、`no_key_hints`、`details_back_keeps_focus_and_seasons_switch`、`tab_to_more_and_enter` 都是 ok。合計 1037 passed＋24 passed，failed 0 | PASS |

## 驗收 3：服務請求

- 11 次的 log 沒有 `http://` 或 `https://`。也沒有 `msl`、`graphql`、`shakti`。
- 目錄是 `[browse] fake catalog`。播放是 `[browse] fake play id=89812: sintel`、`[testcontent] license end (no-auth proxy: no release request)`。

## REQ-UX-085 相關的單元測試

`docs/test-reports/.merge-PR-438.log`：`keynav_tab_order`、`keynav_card_grid`、`grid_step_rules`、`keynav_enter_cards`、`keynav_season_menu`、`keynav_reveal_and_rings`、`season_menu_mouse`、`season_menu_and_episodes`、`details_season_menu_keys` 都是 ok。

## 和 platform 報告不同的地方

- platform 的 (2)、(5) 只引用單元測試。本報告用執行檔實測，有 log 與截圖。
- platform 的 k3 選選集第 1 張（影集 89811，`play request id=89811101`），沒有測播放結束後的焦點。本報告選第 2 張（電影 89812），確認 `Esc` 後 `details focus=collection index=1`。
- platform 的 k2 換季後 0.5 秒有 `page=episodes ready`。本報告是 13 ms（`ms=12`）。都在 2 秒內。
- platform 沒有測 1 季的影集與電影的 `Tab` 順序。本報告有測（t2、t3）。
- 執行檔大小差 16 bytes，原因見開頭。

## 未驗證

- (6) 滑鼠的停留與點選：驗收只要求按鍵，沒有實測。依單元測試 `season_menu_mouse` 判定。
- REQ-UX-079 (4) 的「評分」：假服務沒有評分按鈕，無法測播放鍵到評分的 `→`。
- 驗收 2 沒有用合併前（`5633374e`）的執行檔跑同一組按鍵比對。判定依 REQ 驗收文字與單元測試。

## 其他觀察（不在驗收內）

- r3：在第 1 季選第 2 集再換到第 2 季，`Enter` 播放第 2 季第 1 集（`89851201`）。換季後集的焦點回到第 1 集。REQ-UX-083 (3) 只要求有 `loading show kind=play`，這和本任務無關。
- m 的第 1 張截圖：季選單的清單蓋住第 1 集右邊的片長。清單在最上層，和設計文件第 4 節相同。

## v0.8.0-rc.1 重測

- **版本：** v0.8.0-rc.1（`9c0ecc6a`）
- **執行檔：** `~/.local/bin/omniplay-rc`（32008832 bytes，sha256 開頭 `e2048f3e18e79532`，`--version` 印 `omniplay 0.1.0 (9c0ecc6a)`）
- **判定：** PASS
- **日期：** 2026-12-22 21:24
- **執行環境：** 和上方相同。每次用新的暫時 `HOME` 與 4 個 `XDG_*`，開視窗的指令加主 tree 的 `tools/headless.sh`。假資料取自 `9c0ecc6a` 的 `tests/fixtures/browse`，和 main 實測用的相同（`diff -r` 沒有差別）。
- **腳本：** 和上方的 t1、t2、t3、g、e1、e2、m、r3、r9a、r9b、r9c 相同（同一份 `run.sh`，只換執行檔與假資料的路徑）。11 次的結束碼都是 0，`panic`、`unknown action`、`script: bad` 都是 0 行。
- **程式碼：** `a25d367d` 到 `9c0ecc6a` 之間，`src`、`tools`、`tests`、`Cargo.*` 沒有改動。

比對方法：把 main 與 rc.1 的 log 去掉時間與毫秒數後比較。

| 次 | `[browse]` 與 `[fake]` 的事件行（main/rc） | 每個按鍵前的穩定 layout 行 | 最後的 layout 行 |
|---|---|---|---|
| t1 | 73/73，相同 | 11/11 相同 | 相同 |
| t2 | 68/68，相同 | 8/8 相同 | 相同 |
| t3 | 68/68，相同 | 9/9 相同 | 相同 |
| g | 87/87，相同 | 18/18 相同 | 相同 |
| e1 | 84/84，相同 | 13/13 相同 | 相同 |
| e2 | 79/79，相同 | 10/10 相同 | 相同 |
| m | 87/87，相同 | 17/17 相同 | 相同 |
| r3 | 84/84，相同 | 10/10 相同 | 相同 |
| r9a | 55/55，相同 | 5/5 相同 | 相同 |
| r9b | 58/58，相同 | 5/5 相同 | 相同 |
| r9c | 60/60，相同 | 6/6 相同 | 相同 |
- 捲動動畫中途的 layout 行有幾 px 的差異，這是取樣時間不同。每個按鍵前與最後的 layout 行都相同。
- 截圖 g-a：焦點在類似影片第 3 列第 1 張卡片，有白色焦點框。
