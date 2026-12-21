# qa 報告：UX-ROW-PREFETCH

- **Issue：** #360（PR #364）
- **需求：** REQ-BRW-013 驗收 (1)～(12)
- **合併 commit：** `45426be6`（0.6.0）。執行檔：用 `git archive` 取出後 build，31270568 bytes，和 platform 的報告相同。
- **日期：** 2026-12-18 20:38～20:50
- **執行環境：**
  - 每次用新的暫時 `HOME` 與 4 個 `XDG_*`。
  - 加主 tree 的 `tools/headless.sh`，視窗 1280x720，1 個畫面 5 張。
  - 設 `OMNIPLAY_NO_AUDIO=1` 與 `NFVIEW_UI_LAYOUT=1`。
  - 指令是 `browse --fake tests/fixtures/browse`，假資料取自 `45426be6`。
  - 腳本先用 `1:key=enter` 選設定檔，t=3.0 起按 8 次下鍵移到第 8 排（「長排測試」，180 張），t=6 起操作。
  - 只用假資料，沒有送服務的請求。
- **延遲：** 假資料的 `config.json` 本來有 `delay_ms: 500`。
  - 「每個請求 500 ms」用 `NFVIEW_INJECT_NET_DELAY=0:120:1:catalog.netflix`，實測 `ms=501`～`517`。
  - REQ 寫的 `0:120:500` 也跑了 1 次，實測 `ms=1016`（見 (7) 的第 2 列）。
- **比較：** 用前 1 個 main（`3d10356f`）以同一個腳本跑 (7)，看請求的種類與時機。

## 結果：PASS

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| (1)～(6) 單元測試 | PASS | 引用 `docs/test-reports/.merge-PR-364.log`：`prefetch_decision`、`prefetch_model_once_per_row`、`prefetch_two_requests_at_once`、`prefetch_fling_target`、`prefetch_arrival_keeps_view`、`prefetch_not_for_rows_passed` 都是 ok。lib `871 passed; 0 failed; 4 ignored` |
| (7) 每 1 秒點右箭頭（請求 501～506 ms） | PASS | `scroll row=8` 的 `target` 從 1177.0 到 41195.0，35 次，每次 +1177.0（1 頁）。最後 `left=175`，看得到第 176～180 張。`end wait` 0 行。4 行 `request` 都是 `ahead=5`（= 1 個畫面） |
| (7) 同上，`0:120:500`（請求 1016 ms） | 參考 | `target` 的結果相同。`end wait` 4 行，各在 `request` 後 1000 ms，比 `loaded` 早 16～17 ms。下 1 次點擊照常往右 1 頁 |
| (8) 同排的 `request` 與 `loaded` 交替 | PASS | (7) 的 `request` 是 `from=20`、`65`、`110`、`155`，4 個。每個 `request` 之後先出現同排的 `loaded`，再出現下 1 個 `request`。`count` 是 45、45、45、25 |
| (8) 請求的種類 | PASS | `[netdelay]` 的行：`home` 1 次、`row` 4 次，和 `3d10356f` 相同 |
| (9) `loaded` 時畫面不動 | PASS | 見下方「(9) 的計算」 |
| (10) 右鍵每 200 ms | PASS | 4 行 `request`，都是 `ahead=9`。4 行 `loaded`，`ms=516`～`517`。`end wait` 0 行。最後 `focus row=8 col=179`（第 180 張） |
| (10) 橫向滾輪每 200 ms 1 格 | PASS | 先 `hover=640,624`，再 `hwheel=-1` 185 次。結果同右鍵：4 行 `ahead=9`，`end wait` 0 行，最後 `col=179` |
| (10) 拖曳加慣性 | PASS | `drag=1100,624,-1000,0,80`。`t=6.113 drag end row=8 pos=1000.0 v=8000` 與 `row=8 request from=20 ahead=0` 在同 1 格。慣性從 1000.0 到 3531.0，933 ms 時到達。`loaded` 在 t=6.630，這時慣性還在動。慣性停在已載入的最後 1 頁（`left=15`） |
| (11) 延遲 5000 ms，每 400 ms 點右箭頭 | PASS | 見下方「(11)」 |
| (12) 只用直向滾輪 | PASS | `wheel=-10` 20 次，再 `wheel=10` 20 次。焦點經過第 0～11 排，`top` 從 0 到 11 再回到 0。排的 `request` 0 行 |
| log | PASS | 8 次執行的結束碼都是 0，`panic` 0 行 |

### (9) 的計算

- 每行 `loaded` 的 `left`、`col`，和前 1 個操作的位置比較。
- 方向鍵與滾輪時，另比較 `loaded` 前後 `scroll row=8` 的 `target`。`target` ÷ 235.4 是最左邊的欄。

| 執行 | `loaded` 的 `left`／`col` | 前 1 個操作 | `target` 換算（前／後） |
|---|---|---|---|
| (7) 500 ms | 10/10、55/55、100/100、145/145 | 箭頭 `left=10`、`55`、`100`、`145` | — |
| (7) 1016 ms | 15/15、60/60、105/105、150/150 | 箭頭 `left=15`、`60`、`105`、`150` | — |
| (10) 右鍵 | 8/12、53/57、98/102、143/147 | 焦點 `col=12`、`57`、`102`、`147` | 8／8、53／53、98／98、143／143 |
| (10) 滾輪 | 同右鍵 | 同右鍵 | 同右鍵 |

- 4 種執行，每次 `loaded` 前後的最左邊與焦點都相同。

### (11)

- 設 `NFVIEW_INJECT_NET_DELAY=5:120:5000:catalog.netflix`。從第 5 秒才加延遲，讓首頁先載入。
- 第 1 次用 `0:120:5000` 時，首頁到 t=7.0 才載入，下鍵在 Netflix 的排出現前就按完，沒有移到第 8 排。所以改成從第 5 秒開始。
- t=6.5 起每 400 ms 點 1 次右箭頭，共 12 次。

| 時間 | log |
|---|---|
| t=6.958 | `arrow=right left=10`，`request from=20 ahead=5` |
| t=7.358 | `arrow=right left=15`，`end wait`（1 次）。之後 9 次點擊不移動，沒有新的 log |
| t=11.200 | 截圖 1 |
| t=12.459 | `loaded from=20 count=45 ms=5500 ... left=15 col=15` |
| t=15.041 | 再點 1 次：`arrow=right left=20`，`target` 從 3531.0 到 4708.0（+1 頁） |

- 截圖 1（等待中）：第 8 排顯示已載入的最後 5 張（第 16～20 張），排尾沒有載入中的文字或圖示。右箭頭照常顯示。排的標記是 `#8 20/180`。
- 截圖沒有 commit。

## 和舊版的比較（參考）

- `3d10356f` 用同一個 (7) 的腳本（每 1 秒點 1 次，請求 500 ms），`request` 也在 `from=20`、`65`、`110`、`155`，時間和新版相差 0.02 秒以內。舊版的 log 是 `row=8 more`，沒有 `ahead=` 與 `end wait`。
- 1 秒 1 頁時，新舊 2 版的請求時機相同。差別出現在 (10) 的右鍵與滾輪：新版在 `ahead=9` 時送出（2 個畫面以內）。
- (7) 用 REQ 原文的 `0:120:500` 時，請求實際是 1016 ms，所以有 `end wait`。REQ 寫的「每個請求延遲 500 ms」對應 `0:120:1`。這和 PR #364 的說明相同。是否要改 REQ 的寫法，由 sa 決定。

## 原始資料

- qa scratchpad 的 `rp/` 下的腳本、`rp/logs/` 與 `rp/shots/`（本機，沒有 commit）。

## v0.6.0-rc.1 重測

- **版本：** v0.6.0-rc.1（`ac350aa67`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `cfbbd0cc7c7c384a`）
- **判定：** PASS（不用帳號的範圍）
- **日期：** 2026-12-21 10:36 CST
- **執行環境：** 暫時的 `HOME` 與 4 個 `XDG_*`。指令加主 tree 的 `tools/headless.sh`。設 `OMNIPLAY_NO_AUDIO=1`、`NFVIEW_UI_LAYOUT=1`、`timeout 90`、`NFVIEW_INJECT_NET_DELAY=0:120:1:catalog.netflix`（和 main 報告相同）。假資料是 `ac350aa67` 的 `tests/fixtures/browse`。視窗 1280x720。負載 load1 約 20。log 沒有 http 請求。
- **重跑：** main 報告的 (10) 右鍵 1 次。`1:key=enter`，t=3.0 起下鍵 8 次移到第 8 排（180 張），t=6.0 起每 200 ms 按 1 次右鍵，共 185 次。

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| (10) 右鍵每 200 ms：請求 | PASS | 4 行 `request`：`t=7.816 row=8 request from=20 ahead=9`、`from=65 ahead=9`、`from=110 ahead=9`、`from=155 ahead=9` |
| (10) 右鍵每 200 ms：到達 | PASS | 4 行 `loaded`，`ms=516`～`517`，`count` 是 45、45、45、25。最後 `total=180 next=-` |
| (10) 沒有停在排尾 | PASS | `end wait` 0 行。最後 `t=42.800 focus row=8 col=179`（第 180 張） |
| (8) `request` 與 `loaded` 交替 | PASS | 每個 `request` 之後先出現同排的 `loaded`，再出現下 1 個 `request`。`[netdelay]` 的行：`home` 1 次、`row` 4 次，和 main 相同 |
| (9) `loaded` 時畫面不動 | PASS | `loaded` 的 `left`／`col`：8/12、53/57、98/102、143/147，和 main 相同。`loaded` 前後 `scroll row=8` 的 `target` 不變：1883.20、12476.20、23069.20、33662.20（÷ 235.4 = 8、53、98、143） |
| (7)、(10) 的滾輪與拖曳、(11)、(12) | 引用 | main 報告：PASS |
| (1)～(6) 單元測試 | PASS | 引用 rc 的 `cargo test`（`docs/releases/v0.6.0-rc.1.log`）：`browse::tests::prefetch_decision`、`prefetch_model_once_per_row`、`prefetch_two_requests_at_once`、`prefetch_fling_target`、`prefetch_arrival_keeps_view`、`prefetch_not_for_rows_passed`，都是 ok。lib `925 passed; 0 failed; 4 ignored` |
| log | PASS | 結束碼 0，`panic` 0 行 |
| 帳號實測 | － | 見本節的「Netflix 帳號確認」 |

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
