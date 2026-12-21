# qa 報告：DEF-WHEEL-INERTIA

- **Issue：** #395（PR #396）
- **合併 commit：** `794b5119`（0.6.0）。執行檔：用 `git archive` 取出後 build，31330792 bytes，和 platform 的報告相同。
- **日期：** 2026-12-20
- **方式：** REQ-UX-069 (12) (a)～(h)。數值照 `docs/design/UX-SMOOTH-SCROLL.md` 第 11 節：1 格 100 px，速度上限 2500 px/s，加速度上限照 REQ-UX-068 (8)（9000 px/s²）。
- **執行環境：** 每次用新的暫時 `HOME` 與 5 個 `XDG_*`。開視窗的指令加主 tree 的 `tools/headless.sh`，視窗 1280x720。設 `OMNIPLAY_NO_AUDIO=1` 與 `NFVIEW_UI_LAYOUT=1`。假資料取自 `794b5119`（`tests/fixtures/browse`，(h) 的字幕清單用 `tests/fixtures/subs-40/`）。只用假資料與公開測試內容，沒有送服務的請求。
- **腳本：** 直向滾輪是 `wheel=-1`（`Line` 單位，往下）。連續 5 格與 10 格的間隔是 33 ms。

| 執行 | 腳本（摘要） |
|---|---|
| abc | 滑鼠在排外。t=4 往下 1 格。t=6 起往下 5 格。t=10 起往下 5 格，t=10.4 往上 1 格 |
| d | t=4 起往下 5 格，t=4.4 在卡片上按下，t=4.45 放開。t=7 起往下 5 格，t=7.4 按下鍵 |
| e | t=3、6、9 起各往下 10 格，到頁底。t=13 起滑鼠在最後 1 排上，再往下 10 格 |
| etop | 在頁頂往上 1 格 |
| f | 開詳細頁，滑鼠在集數清單上，往下 1 格 |
| g1、g2 | REQ-UX-069 (2)：往上拖 300 px，用 100 ms 後放開。t=3.3 往下 1 格（g1），往上 1 格（g2） |
| h | 排上橫向滾輪 5 次、右箭頭 1 次、下鍵 2 次。字幕清單：下鍵 55 次、滾輪往上與往下各 1 次 |

- **計算：** 照 REQ-UX-068 (8)。速度是相鄰 2 行 `[ui] scroll` 的 `pos` 差除以 `ms` 差。加速度是相鄰 2 個速度的差除以時間差。

## 結果：PASS

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| (a) 往下 1 格 | PASS | `fling v=275 src=wheel`。45 行，0 → 100.00（設計值 100 px），715.6 ms 停下（≤ 2 秒），單調，誤差 0.00。最大加速度 5139 px/s² |
| (b) 往下 5 格 | PASS | `fling v` 依序是 275、386、469、536、595。99 行，100 → 600.00，總移動量 500.00（最小值 500 px），1634.26 ms 停下，單調。最大速度 580 px/s（上限 2500），最大加速度 5097 px/s² |
| (c) 5 格後往上 1 格 | PASS | 速度從 580 降到 42，再變成 −65，最大是 −257 px/s，之後逐漸到 0。最遠 815.23，停在 716.04（往回 99.19 px）。最大加速度 6508 px/s²。速度最大 580 px/s，相鄰 2 行的差都在速度上限內 |
| (d) 滑動中按下卡片 | PASS | t=4.400 按下，下 2 行是 173.38、181.90，t=4.434 `fling stop`，之後到 t=7 沒有 `scroll page` 行。沒有 `page=details` |
| (d) 滑動中按下鍵 | PASS | t=7.401 按下鍵，同一格 `fling stop`。焦點照 REQ-BRW-011 移到 `row=3`，頁面用動畫捲到 519.65 |
| (e) 頁底 | PASS | 第 3 次的 10 格：2000 → 2546.78，105 行，單調，最遠就是 2546.78（頁底），沒有回彈。最大加速度 5294 px/s²。t=13 起在最後 1 排再往下 10 格：`wheel dy=100 scroll=2547`，沒有 `fling` 與 `scroll page` 行，位置不變 |
| (e) 頁頂往上 1 格 | PASS | `wheel dy=-100 scroll=0`，沒有 `fling` 與 `scroll page` 行 |
| (f) 詳細頁往下 1 格 | PASS | `fling v=263 src=wheel`，`details wheel top=2 focus=3`。`scroll details` 43 行，92.00 → 184.00（1 集），684.01 ms 停下，單調，誤差 0.00。最大加速度 5094 px/s² |
| (g) 撥動中往下 1 格 | PASS | `fling v=2400 src=drag`，t=3.326 `fling v=1850 src=wheel`。速度 1874 → 1848（99%，≥ 80%），之後逐漸變小，停在 1600.00。單調，最大加速度 3222 px/s² |
| (g) 撥動中往上 1 格 | PASS | t=3.328 `fling v=1851 src=wheel`。速度從 1938 逐漸減到 −10，再到 −257，之後逐漸到 0。最遠 990.99，停在 891.96。最大速度 2374 px/s，沒有跳動 |
| (h) 排上的橫向滾輪 | PASS | 5 次：焦點 `col=1` 到 `col=5`，第 5 次 `row=0` 平滑捲動 1 張（235.4，199.23 ms，單調）。`fling` 0 行 |
| (h) 右箭頭與下鍵 | PASS | 右箭頭 `arrow=right left=6`，1 頁 400.07 ms。下鍵 2 次：193.7 ms、208.62 ms，單調，誤差 0 |
| (h) 字幕清單 | PASS | 下鍵 55 次是 1 段連續移動（250 行，0 → 1086），單調。滾輪往上 209.22 ms，往下 195.33 ms，單調，誤差 0。`fling` 0 行 |
| log | PASS | 9 次執行的結束碼都是 0。`panic` 0 行，`unknown action` 0 行 |

- (a)～(c)、(h) 的數值和 platform 的報告相同或差 2%。

## 其他

- (d)：按下後還有 2 行 `scroll page`，之後 `fling stop`（34 ms）。和 UX-FLICK-SCROLL 的 qa (5) 判讀相同。
- (d)：按下鍵停止滑動時，速度從約 580 px/s 直接變成下鍵動畫的起步速度。設計文件第 11.6 節寫明按鍵立刻停止慣性。
- (e)：在頁底送的 10 格沒有移動，log 只有 `wheel dy=100`。設計文件第 11.5 節寫明目標不變時不印 `fling`。
- (h) 的下鍵與排的箭頭，加速度大於 9000 px/s²（例如下鍵約 19000 px/s²）。設計文件第 2.2 節寫明 `A` 和移動距離成正比，(8) 的上限只限直向滾輪。
- 單元測試引用 `docs/test-reports/DEF-WHEEL-INERTIA.md`：lib 902 passed，0 failed。

## 原始資料

- qa scratchpad 的 `wi/run.sh`、`wi/an.py` 與各次的 log（本機，沒有 commit）。

## v0.6.0-rc.1 重測

- **版本：** v0.6.0-rc.1（`ac350aa67`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `cfbbd0cc7c7c384a`）
- **判定：** PASS（不用帳號的範圍）
- **日期：** 2026-12-21 10:34 CST
- **執行環境：** 每次執行用新的暫時 `HOME` 與 4 個 `XDG_*`。指令加主 tree 的 `tools/headless.sh`。設 `OMNIPLAY_NO_AUDIO=1`、`NFVIEW_UI_LAYOUT=1`、`timeout 90`。假資料是 `ac350aa67` 的 `tests/fixtures/browse`。視窗 1280x720。負載 load1 約 20～32。log 沒有 http 請求。
- **重跑：** main 報告的 abc 腳本 1 次。`1:key=enter;3:hover=640,300`（滑鼠在排外）。滾輪：t=4 往下 1 格。t=6.000 起往下 5 格（間隔 33 ms）。t=10.000 起往下 5 格，t=10.4 往上 1 格。
- **計算：** 速度是相鄰 2 行 `[ui] scroll page` 的 `pos` 差除以 `ms` 差。加速度是相鄰 2 個速度的差除以時間差。

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| (a) 往下 1 格 | PASS | `fling v=275 src=wheel`。46 行，0.00 → 100.00，737.56 ms 停下（≤ 2 秒），單調，誤差 0.00。最大加速度 5208 px/s²。main：715.6 ms，5139 px/s² |
| (b) 往下 5 格 | PASS | `fling v` 依序 275、386、468、536、593。101 行，100.00 → 600.00（總移動量 500.00），1653.39 ms 停下，單調。最大速度 579 px/s（上限 2500），最大加速度 5168 px/s²。main：1634.26 ms，580 px/s，5097 px/s² |
| (c) 5 格後往上 1 格 | PASS | t=10.424 `fling v=492 src=wheel`。最遠 815.43，停在 716.25（往回 99.18 px），誤差 0.00。最大速度 580 px/s，最大加速度 6527 px/s²。main：最遠 815.23，停在 716.04，6508 px/s² |
| (d)～(h) | 引用 | main 報告：PASS |
| 單元測試 | PASS | 引用 rc 的 `cargo test`（`docs/releases/v0.6.0-rc.1.log`）：`browse_scroll::tests::wheel_inertia_end_of_page`、`wheel_inertia_is_a_fling_and_scales`、`wheel_inertia_notches`、`wheel_inertia_other_way`、`wheel_during_fling`，`browse::tests::wheel_inertia_stops`、`wheel_during_page_fling`、`wheel_details_episode_list`，都是 ok。lib `925 passed; 0 failed; 4 ignored` |
| log | PASS | 結束碼 0。`panic` 0 行，`unknown action` 0 行 |
| 使用者桌面上的滾輪慣性手感 | 未驗證 | pm 計畫第 4 節 |

- (a)～(c) 的數值和 main 報告差 3% 以內。
- DEF-WHEEL-SMOOTH 的 rc 重測（s8 腳本）也量到同樣的慣性。停下時間：1 格 734.43 ms，5 格（33 ms）1649.89 ms，5 格（100 ms）1765.42 ms。3 種都單調，誤差 0.00。
