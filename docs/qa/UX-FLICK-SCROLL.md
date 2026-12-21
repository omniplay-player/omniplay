# qa 報告：UX-FLICK-SCROLL

- **Issue：** #347（PR #352）
- **合併 commit：** `000e8f4e`（0.6.0）。執行檔：用 `git archive` 取出後 build，大小 31257136 bytes，和 platform 的報告相同。
- **日期：** 2026-12-18 17:53～17:57
- **方式：** REQ-UX-069 驗收 (1)～(11)。(1)～(8) 用 PR #352 的腳本。platform 沒有重跑的 (6)、(8) 的排與沒有開始階段的情況、(9)、(10)、詳細頁的集數清單，qa 也都執行。
- **執行環境：**
  - 每次用新的暫時 `HOME` 與 4 個 `XDG_*`。
  - 開視窗的指令加主 tree 的 `tools/headless.sh`，視窗 1280x720。
  - 設 `OMNIPLAY_NO_AUDIO=1` 與 `NFVIEW_UI_LAYOUT=1`。
  - 假資料 `tests/fixtures/browse` 取自 `000e8f4e`。
  - 每個腳本先用 `1:key=enter` 選設定檔，最後按 `Esc` 與 `q`。
  - 只用假資料與 Sintel，沒有送服務的請求。
- **計算：** 用 qa 的 Python 腳本，把 `[ui] scroll` 行依觸發的腳本步驟分段。
  - `n` 是行數。
  - `ms_eq` 是 `pos` 第 1 次等於 `target` 時的 `ms`。
  - `mono` 表示 `pos` 只往同一個方向變化。

## 結果：PASS（(11) 不能驗證）

| 驗收項目 | 腳本 | 判定 | 證據 |
|---|---|---|---|
| (1) 拖曳後停住再放開 | `3:drag=640,640,0,-300,300,200` | PASS | `fling v=0 src=drag`，`drag end page pos=300.0`。之後沒有 `scroll page` 行 |
| (2) 快速拖曳 | `3:drag=640,640,0,-300,100,0` | PASS | `fling v=3000 src=drag`。`scroll page` 89 行，300.0 到 1800.0，`mono=True`，1517 ms 停下（2 秒內）。總捲動量 1800 px |
| (3) 排的慣性與對齊 | `3:drag=900,550,-200,0,200,0` | PASS | `fling v=900`。`scroll row=0` 102 行，200.0 到 706.2（3 × 235.4，對齊卡片），`mono=True`，1700 ms。`scroll page` 0 行 |
| (4) 4 px 是點擊 | `3:drag=160,550,4,0,40,0` | PASS | `page=details open id=81034 kind=show` |
| (4) 10 px 是拖曳 | `3:drag=160,550,10,0,40,0` | PASS | `drag row=0`，沒有 `page=details`。排已在左端，`drag end row=0 pos=0.0`，沒有超出 |
| (5) 滑動中按下 | (2) 加 `3.5:press=160,550;3.55:release=160,550` | PASS | `fling v=2400`，目標 1500.0。t=3.511 按下，下一格 `pos=1004.8`，t=3.544 `fling stop`，之後 `scroll` 0 行（1 格內停止）。沒有 `page=details` |
| (6) 頁底 | `2:wheel=-60;4:drag=640,650,0,-300,100,0` | PASS | 滾輪先捲到底 2348.9。拖曳放開時 `fling v=2400`，`drag end page pos=2348.9`。整個執行中 `pos` 的最大值是 2348.9，沒有超過底端 |
| (7) 斜向拖曳只捲排 | `3:drag=900,550,-100,20,100,0` | PASS | `scroll row=0` 103 行，100.0 到 706.2，`mono=True`。`scroll page` 0 行 |
| (8) 觸控板，結束 | `3:hover=640,640;3.1:swipe=0,-30,10,10` | PASS | 移動 10 次後 `fling v=2400 src=ended`，這時 `pos=300.0`（手指在時捲動 300 px）。之後 92 行，到 1500.0，`mono=True`，1516 ms |
| (8) 觸控板，100 ms 備援 | 同上加 `,noend` | PASS | `fling v=2400 src=timeout t=3.333 last=3.233`，最後 1 次移動後 100 ms。`pos=300.0` 開始，到 1500.0，`mono=True` |
| (8) 觸控板，排上的橫向 | `3:hover=900,550;3.1:swipe=-30,0,10,10` | PASS | `fling v=3000 src=ended`，`scroll row=0` 104 行，300.0 到 1883.2（8 × 235.4，對齊卡片），`mono=True`，1718 ms |
| (8) 沒有開始階段 | `hwheel=-1`；`pan=-30,0` 2 次；`wheel=-1`；`pan=0,-30` | PASS | 整個執行中 `fling` 0 行。`hwheel=-1`：焦點 `col=1`。2 次 `pan=-30,0` 累加到 1 格：焦點 `col=2`。`wheel=-1`：`scroll page` 0.0 到 40.0，183 ms。`pan=0,-30`：40.0 到 70.0，181 ms |
| (9) 全螢幕，(2) | `2:fullscreen=on;4:drag=960,960,0,-300,100,0` | PASS | 全螢幕的版面：`tile=290.8x163.6 cols=6 step=298.8`。`fling v=3000 src=drag`，300.0 到 1800.0，`mono=True`，1500 ms。和視窗模式相同 |
| (9) 全螢幕，(4) 4 px | 卡片 (205,568)，`drag=205,568,4,0,40,0` | PASS | `page=details open id=81034 kind=show` |
| (9) 全螢幕，(4) 10 px | 同上，10 px | PASS | `drag row=0`，沒有 `page=details` |
| (10) 播放畫面中央 | `test-play 30`：`3:key=f;5:drag=960,540,0,-300` | PASS | `fullscreen=true via=F`。t=5.005 到 t=8.011 之間沒有 `drag`、`fling`、`seek`，沒有暫停。時間照常前進（`mono t=5.0s play=5.000s`） |
| (10) 進度條 | `8:drag=200,982,600,0` | PASS | `seek via=drag target=379.743 from=5.763`，`seek frame shown pts=379.750`（1662 ms） |
| 詳細頁的集數清單 | `3:key=enter;5:drag=640,620,0,-300,100,0` | PASS | `drag details`，`fling v=2400 src=drag`。`scroll details` 34 行，392.0 到 828.0，`mono=True`，549 ms |
| (11) 觸控螢幕 | — | 不能驗證 | 這台機器沒有觸控螢幕。輸入裝置只有觸控板（ASUE120A）與鍵盤。照 REQ 記為不能驗證 |

| 其他驗收 | 判定 | 證據 |
|---|---|---|
| 1. 設計文件 | PASS | `docs/design/UX-FLICK-SCROLL.md` 在 main（236 行） |
| 3. 單元測試 | PASS | 引用 `docs/test-reports/.merge-PR-352.log`：`browse::tests::flick_click_threshold`、`flick_fast_drag_flings_and_press_stops`、`flick_row_drag_aligns`、`flick_slow_drag_no_fling`、`flick_stops_at_page_end`、`flick_threshold_is_egui_click_limit`、`flick_touchpad`、`script_drag_items`，`browse_scroll::tests::fling_monotonic_stops_in_time`、`fling_stops_at_end`、`row_fling_then_align` 都是 ok。lib `853 passed; 0 failed; 4 ignored` |
| 4. 閒置 CPU | 引用 | qa 沒有重量。PR #352：改前改後都是 `cpu_avg=0.0% cpu_max=0.0%` |
| log | PASS | 18 次執行結束碼都是 0。`panic` 0 行，`unknown action` 0 行 |

## 和 platform 報告不同的數值

- (2) 與 (9) 的速度是 `v=3000`，目標 1800.0。platform 的 (2) 是 `v=2400`，目標 1500.0。
- (3) 是 `v=900`，platform 是 `v=800`。停的位置相同（706.2）。
- 速度是放開前 100 ms 的平均，腳本的移動事件落在哪一格會改變這個值。2 個數值都符合驗收：`pos` 單調，2 秒內停下，總捲動量大於 300 px。

## 原始資料

- qa scratchpad 的 `flick/run.sh`、`scroll/seg.py` 與各次的 log（本機，沒有 commit）。

## v0.6.0-rc.1 重測

- **版本：** v0.6.0-rc.1（`ac350aa67`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `cfbbd0cc7c7c384a`）
- **判定：** PASS（不用帳號的範圍）。(3) 有 1 點交 qa 判斷，見下方。
- **日期：** 2026-12-21 10:34～10:36 CST
- **執行環境：** 每次執行用新的暫時 `HOME` 與 4 個 `XDG_*`。指令加主 tree 的 `tools/headless.sh`。設 `OMNIPLAY_NO_AUDIO=1`、`NFVIEW_UI_LAYOUT=1`、`timeout 90`。假資料是 `ac350aa67` 的 `tests/fixtures/browse`。視窗 1280x720。每個腳本先用 `1:key=enter`。負載 load1 是 20～32（10:35:16 是 32.26）。log 沒有 http 請求。
- **重跑：** main 報告的 (2)、(3)、(4) 的腳本。(3) 跑 3 次。

| 驗收項目 | 腳本 | 判定 | 證據 |
|---|---|---|---|
| (2) 快速拖曳 | `3:drag=640,640,0,-300,100,0` | PASS | `fling v=2400 src=drag`，`drag end page pos=300.0`。`scroll page` 92 行，300.00 → 1500.00，單調，`ms_eq=1483.58`（2 秒內） |
| (3) 排的慣性與對齊，第 1 次 | `3:drag=900,550,-200,0,200,0` | PASS（見下方） | `fling v=700`，`drag end row=0 pos=200.0`。`row=0` 104 行，最遠 550.00，停在 470.80（2 × 235.4，對齊卡片，誤差 0.00），1695.45 ms。`scroll page` 0 行 |
| (3) 第 2 次 | 同上 | PASS（見下方） | `fling v=700`。最遠 550.00，停在 470.80，1695.04 ms |
| (3) 第 3 次 | 同上 | PASS | `fling v=800`。200.00 → 706.20（3 × 235.4），單調，1700.11 ms。和 platform 的報告相同 |
| (4) 4 px 是點擊 | `3:drag=160,550,4,0,40,0` | PASS | `t=3.083 page=details open id=81034 kind=show` |
| (4) 10 px 是拖曳 | `3:drag=160,550,10,0,40,0` | PASS | `drag row=0`，`drag end row=0 pos=0.0`，沒有 `page=details` |
| (1)、(5)～(11)、詳細頁的集數清單 | — | 引用 | main 報告：PASS，(11) 不能驗證 |
| 單元測試 | — | PASS | 引用 rc 的 `cargo test`（`docs/releases/v0.6.0-rc.1.log`）：`browse::tests::flick_click_threshold`、`flick_fast_drag_flings_and_press_stops`、`flick_row_drag_aligns`、`flick_slow_drag_no_fling`、`flick_stops_at_page_end`、`flick_threshold_is_egui_click_limit`、`flick_touchpad`、`script_drag_items`，`browse_scroll::tests::fling_monotonic_stops_in_time`、`fling_stops_at_end`、`row_fling_then_align`，都是 ok。lib `925 passed; 0 failed; 4 ignored` |
| log | — | PASS | 6 次執行結束碼都是 0。`panic` 0 行，`unknown action` 0 行 |
| 使用者桌面上的撥動手感 | — | 未驗證 | pm 計畫第 4 節 |

### (3) 和 main 不同的地方

- 負載高（load1 約 32）時，2 次的放開速度是 `v=700`。main 是 `v=900`，platform 是 `v=800`。
- `v=700` 時，慣性先滑到終點 550.00（200 + 700 × 1.5 ÷ 3），再往回 79.2 px，對齊最近的卡片 470.80。`pos` 不是單調。
- 這個動作照設計文件 `docs/design/UX-FLICK-SCROLL.md` 第 78 行：「慣性的終點在 2 張卡片之間時，先滑到終點。再用 REQ-UX-068 的動畫移到最近的卡片」。程式是 `src/browse.rs` 的 `release()`（`fling_end` 後 `a.fling(kept, fd, target, step, now)`）。
- REQ-UX-069 (3) 有 2 個條件：停下後，第 1 張看得到的卡片對齊排的左邊界（誤差 ≤ 2 px），而且頁面的直向位置不變。3 次都符合，所以判定 PASS。
- 終點離前 1 張卡片較近時，畫面會往回 1 小段。這是設計的行為，不是 rc 的回歸。是否要改，交 lead 判斷。
