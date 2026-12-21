# qa 報告：UX-SMOOTH-SCROLL

- **Issue：** #338（PR #342）
- **合併 commit：** `0d871360`（0.6.0）。執行檔：用 `git archive` 取出後 build，大小 31184264 bytes，和 platform 的報告相同。
- **日期：** 2026-12-18 00:42
- **方式：** REQ-UX-068 驗收 (1)～(7)。用 PR #342 的 3 個腳本：
  - s1：`browse --fake tests/fixtures/browse`，驗收 (1)～(6) 的首頁、排、詳細頁。
  - s7：同樣的假資料，驗收 (7)。
  - sub：`test-play 40` 加 `tests/fixtures/subs-40/` 的 40 個字幕（每個檔案 1 個 `--subs`），驗收 (6) 的字幕清單。
- **執行環境：** 每次用新的暫時 `HOME` 與 4 個 `XDG_*`。開視窗的指令加主 tree 的 `tools/headless.sh`，視窗 1280x720。設 `OMNIPLAY_NO_AUDIO=1` 與 `NFVIEW_UI_LAYOUT=1`。假資料取自 `0d871360`。負載 load1 是 14.06。只用假資料與 Sintel，沒有送服務的請求。
- **計算：** 用 qa 的 Python 腳本，把 `[ui] scroll` 行依觸發的腳本步驟分段。
  - `n` 是行數。
  - `ms_eq` 是 `pos` 第 1 次等於 `target` 時的 `ms`。
  - `mono` 表示 `pos` 只往同一個方向變化。
  - `err` 是最後的 `pos` 和 `target` 的差。

```
page      by=[t=3.000 wheel=-1] n=14 first=0.0 end=40.0 targets=40 ms_eq=179 mono=True err=0
row=0     by=[t=5.000 hwheel=-1] n=14 first=0.0 end=235.4 targets=235.4 ms_eq=197 mono=True err=0
row=0     by=[t=6.501 tap=1258,510] n=24 first=376.0 end=1412.4 targets=1412.4 ms_eq=400 mono=True err=0
page      by=[t=8.001 key=down] n=15 first=40.0 end=123.8 targets=123.8 ms_eq=182 mono=True err=0
page      by=[t=9.000 wheel=-3] n=15 first=123.8 end=243.8 targets=163.8,203.8,243.8 ms_eq=214 mono=True err=0
page      by=[t=10.000 wheel=-1] n=20 first=243.8 end=243.8 targets=283.8,243.8 ms_eq=281 mono=False err=0
details   by=[t=12.400 key=down] n=14 first=92.0 end=184.0 targets=184 ms_eq=184 mono=True err=0
（詳細頁再按 5 次下鍵，每次 +92，ms_eq=184～185，都是 mono=True err=0）
menu=subs by=[t=14.506 wheel=1080,400,3000] n=13 first=1086.0 end=0.0 targets=0 ms_eq=200 mono=True err=0
menu=subs by=[t=16.006 wheel=1080,400,-3000] n=14 first=0.0 end=1086.0 targets=1086 ms_eq=199 mono=True err=0
```

## 結果：PASS

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| 1. 設計文件 | PASS | `docs/design/UX-SMOOTH-SCROLL.md` 在 main（platform 報告：152 行） |
| 2. (1) 直向滾輪 1 格 | PASS | 14 行，179 ms 到 40.0（150～250 ms），單調，誤差 0 |
| 2. (2) 橫向滾輪 1 次 | PASS | `row=0` 14 行，197 ms 到 235.4（1 張），單調，誤差 0 |
| 2. (2) 右箭頭 1 次 | PASS | `row=0` 24 行，400 ms 到 1412.4（1 頁），在 300～500 ms 內，單調，誤差 0 |
| 2. (3) 下鍵讓焦點到畫面外的排 | PASS | `page` 15 行，182 ms 到 123.8，單調，誤差 0 |
| 2. (4) 100 ms 內往下 3 格 | PASS | 目標 163.8 → 203.8 → 243.8。最後的目標是起點 123.8 加 3 × 40，誤差 0。`pos` 單調，沒有往回跳 |
| 2. (5) 動畫中往上 1 格 | PASS | `t=10.086 script wheel=1` 前 1 行是 `pos=275.7 target=283.8 ms=82`。下 1 行 `pos=278.6 target=243.8 ms=98`，之後 270.6、264.0、258.5 往上，到 243.8。`pos` 沒有跳到 283.8 |
| 2. (6) 詳細頁 | PASS | 下鍵 6 次，每次 14 行，+92（1 集），184～185 ms，單調，誤差 0 |
| 2. (6) 字幕清單 | PASS | 滾輪往上 13 行、往下 14 行，200 ms 與 199 ms，單調，誤差 0。下鍵 55 次是 1 段連續移動（251 行，0 → 1086），單調。`t=12.506 subtitles=zh-Hant via=menu-key`。捲到底的截圖：`zh-Hant` 與「台灣用語：開」完整可見 |
| 2. (7) REQ-UX-003 | PASS | s7：右箭頭 2 次 `row=0 arrow=right left=5`、`left=10`，左箭頭 1 次 `arrow=left left=5`（N = 5）。每次 400 ms 到達，單調。REQ-UX-003 現在寫照 REQ-UX-068 的箭頭時間（300～500 ms，暫定 400 ms） |
| 2. (7) REQ-UX-053 | PASS | 滑鼠在第 2 排上，`hwheel=-1` 5 次：焦點 `col=1` 到 `col=5`，每次在 17 ms 內。這段時間沒有 `scroll page` 行。第 5 次 `row=1` 平滑捲動 1 張（235.4，200 ms，單調） |
| 2. (7) REQ-BRW-011 | PASS | 直向滾輪 4 次：`wheel dy=40 scroll=164`、`204`、`244`、`284`，焦點都是 `row=1 col=5 left=1`，沒有移動。每次 183 ms 到達，單調，誤差 0 |
| 2. (7) REQ-UX-054 | PASS | 見上面的字幕清單 |
| 3. 單元測試 | PASS | 引用 `docs/test-reports/.merge-PR-342.log`：`browse_scroll::tests::curve_monotonic_no_overshoot`、`duration_and_direction`、`new_target_from_current_position`、`reverse_from_current_position`、`follow_jumps`、`sync_smooth_or_jump`、`log_format`，`browse::tests::wheel_moves_smoothly`、`row_moves_smoothly`，都是 ok。lib `824 passed; 0 failed; 4 ignored` |
| 4. 閒置 CPU | 引用 | qa 沒有重量。PR #342：改前改後都是 `cpu_avg=0.0% cpu_max=0.0%` |
| log | PASS | 3 次執行結束碼都是 0。`panic` 0 行，`unknown action` 0 行 |

- 數值和 PR #342 與 platform 的報告相同，差 1～3 ms。
- 截圖只在 qa scratchpad，判讀後刪除。

## 原始資料

- qa scratchpad 的 `scroll/run.sh`、`scroll/seg.py` 與各次的 log（本機，沒有 commit）。

## v0.6.0-rc.1 重測

- **版本：** v0.6.0-rc.1（`ac350aa67`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `cfbbd0cc7c7c384a`）
- **判定：** PASS（不用帳號的範圍）
- **日期：** 2026-12-21 10:33～10:34 CST
- **執行環境：** 每次執行用新的暫時 `HOME` 與 4 個 `XDG_*`。指令加主 tree 的 `tools/headless.sh`。設 `OMNIPLAY_NO_AUDIO=1`、`NFVIEW_UI_LAYOUT=1`、`timeout 90`。假資料是 `ac350aa67` 的 `tests/fixtures/browse`。視窗 1280x720。負載 load1 約 20～32。log 沒有 http 請求。
- **重跑：** 2 個腳本，各 1 次。
  - ss1：`1:key=enter;3:hover=640,550;3.5:hwheel=-1;5:tap=1258,550;7:key=down;9:key=enter;...`
  - ss2：`hover=640,550` 後 `hwheel=-1` 每 200 ms 5 次，左鍵 5 次，開詳細頁（id 81034）後下鍵 7 次。
- **注意：** rc 有滾輪慣性（DEF-WHEEL-INERTIA）。直向滾輪的驗收 (1)、(4)、(5) 改照 REQ-UX-069 (12)，見 `DEF-WHEEL-INERTIA` 的 rc 重測。這裡量排、方向鍵、下鍵與詳細頁。
- **計算：** 依觸發的腳本步驟，把 `[ui] scroll` 行分段。`ms_eq` 是 `pos` 第 1 次等於 `target` 時的 `ms`。

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| (2) 排的右箭頭 1 次 | PASS | ss1：`t=5.041 row=0 arrow=right left=5`。`row=0` 24 行，0.21 → 1177.00（1 頁），`ms_eq=399.61`（300～500 ms），單調，誤差 0.00 |
| (2) 橫向滾輪 | PASS | ss2：5 次 `hwheel=-1`，焦點 `col=1`～`col=5`，第 5 次 `row=0` 11 行，0.00 → 235.40（1 張），`ms_eq=217.2`，單調，誤差 0.00 |
| (3) 下鍵讓焦點到畫面外的排 | PASS | ss1：`t=7.000 focus row=1 col=0`。`page` 14 行，0.00 → 123.82，`ms_eq=206.09`，單調，誤差 0.00 |
| (6) 詳細頁 | PASS | ss2：下鍵 7 次，焦點 `episode=4`～`episode=10`。每次 13～14 行，+92（1 集），`ms_eq` 201.24～215.48，單調，誤差 0.00 |
| (7) REQ-UX-053 | PASS | ss2：`hwheel=-1` 每次在 14～18 ms 內移焦點（例如 `t=3.506 script hwheel=-1`、`t=3.523 focus row=0 col=1`） |
| (1)、(4)、(5) 直向滾輪 | 引用 | 改照 REQ-UX-069 (12)，見 DEF-WHEEL-INERTIA 的 rc 重測（PASS） |
| (6) 字幕清單、(7) REQ-UX-003、REQ-BRW-011 | 引用 | main 報告：PASS |
| 單元測試 | PASS | 引用 rc 的 `cargo test`（`docs/releases/v0.6.0-rc.1.log`）：`browse_scroll::tests::curve_monotonic_no_overshoot`、`duration_and_direction`、`new_target_from_current_position`、`reverse_from_current_position`、`follow_jumps`、`sync_smooth_or_jump`、`log_format`，`browse::tests::wheel_moves_smoothly`、`row_moves_smoothly`，都是 ok。lib `925 passed; 0 failed; 4 ignored` |
| log | PASS | 2 次執行結束碼都是 0。`panic` 0 行，`unknown action` 0 行 |
| 使用者桌面上的平滑捲動手感 | 未驗證 | pm 計畫第 4 節 |

- 排的箭頭與下鍵的時間和 main 相同（main：400 ms、182 ms）。
