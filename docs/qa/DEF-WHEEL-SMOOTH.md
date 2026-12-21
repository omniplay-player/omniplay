# qa 報告：DEF-WHEEL-SMOOTH

- **Issue：** #393（PR #394）
- **合併 commit：** `1f3aa5e1`（0.6.0）。執行檔：用 `git archive` 取出後 build，31326808 bytes，和 platform 的報告相同。
- **日期：** 2026-12-20
- **方式：** REQ-UX-068 驗收 (1)～(8)。(1)～(7) 用 UX-SMOOTH-SCROLL 的 qa 的 3 個腳本（`docs/qa/UX-SMOOTH-SCROLL.md`），(8) 加 1 個腳本。
  - s1：`browse --fake tests/fixtures/browse`，驗收 (1)～(6) 的首頁、排、詳細頁。
  - s7：同樣的假資料，驗收 (7)。
  - sub：`test-play 40` 加 `tests/fixtures/subs-40/` 的 40 個字幕，驗收 (6) 的字幕清單。
  - s8：同樣的假資料，滑鼠在排外。t=4 往下 1 格。t=6.000 起每 33 ms 1 格，共 5 格。t=9.0 起每 100 ms 1 格，共 5 格。
- **執行環境：** 每次用新的暫時 `HOME` 與 5 個 `XDG_*`。開視窗的指令加主 tree 的 `tools/headless.sh`，視窗 1280x720。設 `OMNIPLAY_NO_AUDIO=1` 與 `NFVIEW_UI_LAYOUT=1`。假資料取自 `1f3aa5e1`。只用假資料與公開測試內容，沒有送服務的請求。
- **計算：**
  - 依觸發的腳本步驟，把 `[ui] scroll` 行分段。`ms_eq` 是 `pos` 第 1 次等於 `target` 時的 `ms`。`mono` 表示 `pos` 只往同一個方向變化。`err` 是最後的 `pos` 和 `target` 的差。
  - (8)：速度是相鄰 2 行 `[ui] scroll page` 的 `pos` 差除以 `ms` 差。加速度是相鄰 2 個速度的差除以時間差。「最後 1 格之後」是 `ms_eq` 減去第 1 格到最後 1 格的腳本時間差。

```
s1 page      [t=3.004 wheel=-1]   n=14 0.0 → 40.0       ms_eq=207.01 mono=True err=0
s1 row=0     [t=5.001 hwheel=-1]  n=13 0.0 → 235.4      ms_eq=196.27 mono=True err=0
s1 row=0     [t=6.500 tap 右箭頭] n=24 235.61 → 1412.4  ms_eq=398.58 mono=True err=0
s1 page      [t=8.001 key=down]   n=15 40.0 → 123.82    ms_eq=209.2  mono=True err=0
s1 page      [t=9.001 wheel=-3]   n=21 123.82 → 243.82  targets=163.82,203.82,243.82 ms_eq=320.85 mono=True err=0
s1 page      [t=10.000 wheel=-1，t=10.093 wheel=1] n=20 targets=283.82,243.82 ms_eq=305.09 err=0
s1 details   [key=down ×6]        每次 n=14～15，+92，ms_eq=192.92～209.6，mono=True err=0
sub menu=subs [wheel 往上]        n=13 1086.0 → 0.0     ms_eq=202.58 mono=True err=0
sub menu=subs [wheel 往下]        n=13 0.0 → 1086.0     ms_eq=199.98 mono=True err=0
```

## 結果：PASS

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| (1) 直向滾輪 1 格 | PASS | s1：14 行，207.01 ms 到 40.0（150～250 ms），單調，誤差 0。s8：13 行，202.95 ms |
| (2) 橫向滾輪 1 次 | PASS | `row=0` 13 行，196.27 ms 到 235.4（1 張），單調，誤差 0 |
| (2) 右箭頭 1 次 | PASS | `row=0` 24 行，398.58 ms 到 1412.4（1 頁），在 300～500 ms 內，單調，誤差 0 |
| (3) 下鍵讓焦點到畫面外的排 | PASS | `page` 15 行，209.2 ms 到 123.82，單調，誤差 0。s7：`focus row=1 col=0` |
| (4) 100 ms 內往下 3 格 | PASS | 目標 163.82 → 203.82 → 243.82，是起點 123.82 加 3 × 40，誤差 0。`pos` 單調，沒有往回跳 |
| (5) 動畫中往上 1 格 | PASS | 見下面的「往回 1 格」 |
| (6) 詳細頁 | PASS | 下鍵 6 次，每次 +92（1 集），192.92～209.6 ms，單調，誤差 0 |
| (6) 字幕清單 | PASS | 滾輪往上 13 行 202.58 ms，往下 13 行 199.98 ms，單調，誤差 0。下鍵 55 次是 1 段連續移動（247 行，0 → 1086），單調 |
| (7) REQ-UX-003 | PASS | s7：右箭頭 2 次 `row=0 arrow=right left=5`、`left=10`，左箭頭 1 次 `arrow=left left=5`（N = 5）。每次 399.7～403.33 ms 到達，單調 |
| (7) REQ-UX-053 | PASS | 滑鼠在第 2 排上，`hwheel=-1` 5 次：焦點 `col=1` 到 `col=5`，每次在 17 ms 內。第 5 次 `row=1` 平滑捲動 1 張（235.4，200.58 ms，單調） |
| (7) REQ-BRW-011 | PASS | 直向滾輪 4 次：`wheel dy=40 scroll=164`、`204`、`244`、`284`，焦點都是 `row=1 col=5 left=1`。每次 197.75～202.27 ms 到達，單調，誤差 0 |
| (7) REQ-UX-054 | PASS | 見 (6) 的字幕清單 |
| (8) 加速度與停下 | PASS | 見下表 |
| log | PASS | 4 次執行的結束碼都是 0。`panic` 0 行，`unknown action` 0 行 |

### (8) 直向滾輪的加速度（s8）

| 情況 | 行數 | 最大加速度 | 最大速度 | 停下（從開始） | 最後 1 格之後停下 | 單調 | 誤差 |
|---|---|---|---|---|---|---|---|
| 1 格 | 13 | 6351 px/s² | 423 px/s | 202.95 ms | 202.9 ms | 是 | 0.00 |
| 5 格、間隔 33 ms（腳本 6.000～6.132） | 25 | 6522 px/s² | 1060 px/s | 403.36 ms | 264.4 ms | 是 | 0.00 |
| 5 格、間隔 100 ms（腳本 9.0～9.4） | 37 | 6339 px/s² | 481 px/s | 600.98 ms | 194.0 ms | 是 | 0.00 |

- 3 種情況的加速度都 ≤ 9000 px/s²。最後 1 格之後都在 300 ms 內停在目標。
- 數值和 platform 的報告差 1～2%。33 ms 的情況，platform 的 wheel 事件間隔是 151 ms，qa 是 132 ms（腳本時間）。

### 往回 1 格（驗收 (5)）

- t=10.000 往下 1 格（目標 283.82），t=10.093 往上 1 格（目標 243.82）。

```
pos=252.65 target=283.82 ms=71.95
pos=258.91 target=283.82 ms=88.61
pos=266.05 target=243.82 ms=105.20
pos=265.99 target=243.82 ms=121.77
pos=265.52 ...  264.24  262.06  258.87  254.99  251.16  248.04  245.38  244.54  244.04
pos=243.82 target=243.82 ms=305.09
```

- `pos` 沒有跳到前 1 個目標 283.82，最遠到 266.05。之後從這裡往上，到 243.82 停下，誤差 0。
- 收到往上的 1 格後，`pos` 再往下 7.14 px 才停住往回。原因是速度連續（決定 129）。
- 這 2 行之間的加速度約 26000 px/s²。設計文件 `docs/design/UX-SMOOTH-SCROLL.md` 寫明：只有改變方向時，速度不連續，加速度可以超過 `A`。驗收 (8) 不量這個情況。

## 其他

- 下鍵的捲動（84 px，209.2 ms）最大加速度約 13000 px/s²。設計文件寫明 `A` 和移動距離成正比，驗收 (8) 只量直向滾輪。
- 這次合併沒有滾輪慣性（決定 130 另開任務 DEF-WHEEL-INERTIA）。DEF-WHEEL-INERTIA 合併後，(1)、(4)、(5)、(8) 與 (6) 的詳細頁改照 REQ-UX-069 (12) 驗收。
- 單元測試引用 `docs/test-reports/DEF-WHEEL-SMOOTH.md`：lib 894 passed，0 failed。`browse_scroll` 共 20 個測試是 ok。

## 原始資料

- qa scratchpad 的 `ws2/run.sh`、`ws2/seg.py`、`ws2/acc.py` 與各次的 log（本機，沒有 commit）。

## v0.6.0-rc.1 重測

- **版本：** v0.6.0-rc.1（`ac350aa67`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `cfbbd0cc7c7c384a`）
- **判定：** PASS（不用帳號的範圍）
- **日期：** 2026-12-21 10:34 CST
- **執行環境：** 每次執行用新的暫時 `HOME` 與 4 個 `XDG_*`。指令加主 tree 的 `tools/headless.sh`。設 `OMNIPLAY_NO_AUDIO=1`、`NFVIEW_UI_LAYOUT=1`、`timeout 90`。假資料是 `ac350aa67` 的 `tests/fixtures/browse`。視窗 1280x720。負載 load1 約 20～32。log 沒有 http 請求。
- **重跑：** main 報告的 s8 腳本 1 次。`1:key=enter;3:hover=640,300`（滑鼠在排外），t=4 往下 1 格，t=6.000 起每 33 ms 1 格共 5 格，t=9.0 起每 100 ms 1 格共 5 格。排、方向鍵、下鍵、詳細頁的項目見 UX-SMOOTH-SCROLL 的 rc 重測。
- **注意：** rc 有滾輪慣性（DEF-WHEEL-INERTIA）。main 報告寫明：慣性合併後，(1)、(4)、(5)、(8) 改照 REQ-UX-069 (12)。1 格是 100 px，停下的時間上限是 2 秒。加速度上限仍是 9000 px/s²。
- **計算：** 速度是相鄰 2 行 `[ui] scroll page` 的 `pos` 差除以 `ms` 差。加速度是相鄰 2 個速度的差除以時間差。

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| (8) 1 格 | PASS | `fling v=275 src=wheel`。45 行，0.00 → 100.00，734.43 ms 停下，單調，誤差 0.00。最大速度 258 px/s，最大加速度 5111 px/s² |
| (8) 5 格、間隔 33 ms | PASS | `fling v` 依序 275、387、469、537、589。95 行，100.00 → 600.00，1649.89 ms 停下，單調，誤差 0.00。最大速度 575 px/s，最大加速度 5342 px/s² |
| (8) 5 格、間隔 100 ms | PASS | `fling v` 依序 275、366、434、484、517。103 行，600.00 → 1100.00，1765.42 ms 停下，單調，誤差 0.00。最大速度 502 px/s，最大加速度 5282 px/s² |
| (8) 加速度 ≤ 9000 px/s² | PASS | 3 種情況最大 5342 px/s² |
| (2)、(3)、(6) 詳細頁、(7) REQ-UX-053 | PASS | 見 UX-SMOOTH-SCROLL 的 rc 重測：排的箭頭 399.61 ms，橫向滾輪 217.2 ms，下鍵 206.09 ms，詳細頁 201.24～215.48 ms，都單調，誤差 0.00 |
| (6) 字幕清單、(7) REQ-UX-003、REQ-BRW-011 | 引用 | main 報告：PASS |
| 單元測試 | PASS | 引用 rc 的 `cargo test`（`docs/releases/v0.6.0-rc.1.log`）：`browse_scroll::tests::wheel_accel_limit_and_stop`、`speed_and_acceleration_continuous`、`duration_scales`、`step_back_while_target_ahead`、`past_at_target_no_nan`、`scroll_to_after_snap`，都是 ok。lib `925 passed; 0 failed; 4 ignored` |
| log | PASS | 結束碼 0。`panic` 0 行，`unknown action` 0 行 |
| 使用者桌面上的滾輪手感 | 未驗證 | pm 計畫第 4 節 |

- 停下的時間（734～1765 ms）比 main 報告（203～601 ms）長。原因是 rc 有慣性，照 REQ-UX-069 (12) 的 2 秒上限判定。數值和 main 的 DEF-WHEEL-INERTIA 報告（(a) 715.6 ms，(b) 1634.26 ms）差 3% 以內。
