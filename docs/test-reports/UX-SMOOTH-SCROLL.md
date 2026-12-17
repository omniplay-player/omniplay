# 測試報告：UX-SMOOTH-SCROLL

- **Issue／PR：** issue #338，PR #342（head `de1fe34d`）
- **Review：** PASS（issue #338 lead 留言）
- **合併 commit：** `0d871360`（`tools/issue.py merge 342`）
- **版號線：** v0.6.0
- **日期：** 2026-12-18

## 改動檔案（合併 commit 相對 main）

```
 docs/design/UX-SMOOTH-SCROLL.md | 152 +++++++++++++++++
 docs/usage.md                   |  13 ++
 src/browse.rs                   | 174 +++++++++++++++++--
 src/browse_details.rs           |  19 ++-
 src/browse_scroll.rs            | 360 ++++++++++++++++++++++++++++++++++++++++
 src/lib.rs                      |   1 +
 src/player_menu.rs              |  83 +++++++--
 src/theme.rs                    |  13 ++
```

首頁、排、詳細頁、字幕清單的捲動改成平滑動畫（REQ-UX-068）。動畫中加新目標時，從目前位置開始，目標累加。`NFVIEW_UI_SCRIPT` 新增 `hwheel=<n>`。`NFVIEW_UI_LAYOUT=1` 時印 `[ui] scroll <對象> pos= target= ms=`。

## 檢查程序

1. 合併前確認 PR head 是 `de1fe34d`，分支的基底是新歷史（`c895a66` 是它的祖先）。`git merge-tree` 對 main 沒有衝突。
2. 合併前確認 `git log origin/main..main` 的作者都是 `wusung`。
3. 合併經 `tools/lowload.sh --max 99 --hold 1` 取得 `nfperf.lock` 後執行，再執行 `tools/issue.py merge 342`。合併後確認 PR 的 Actions 都通過。
4. 從 `../wt/platform-merge` 複製執行檔。它的 `src`、`tests`、`Cargo.*` 和合併 commit 相同。
5. 用新執行檔執行 PR 的 browse 腳本 1 次。指令加主 tree 的 `tools/headless.sh`，設 `NFVIEW_UI_LAYOUT=1` 與 `OMNIPLAY_NO_AUDIO=1`，用暫時的 `HOME` 與 4 個 XDG 變數，假資料是 `tests/fixtures/browse`。
6. 用 Python 把 `[ui] scroll` 的 log 依觸發的腳本步驟分段，算每段的到達時間、是否單調、最後的誤差。
7. 用 `tools/regress.sh` 比較新執行檔與前次結果（DEF-NAVBAR-HIGHLIGHT 合併後）。

只用假資料。platform 沒有送服務的請求。

## 結果

`[ui] scroll` 依觸發步驟分段。`ms_eq` 是 pos 第 1 次等於 target 時的 ms：

```
page      by=[t=3.000 wheel=-1] n=13 start=0.0 end=40.0 ms_eq=184 mono=True err=0.0
row=0     by=[t=5.000 hwheel=-1] n=13 start=0.0 end=235.4 ms_eq=201 mono=True err=0.0
row=0     by=[t=6.500 tap=1258,510] n=24 start=376.5 end=1412.4 ms_eq=400 mono=True err=0.0
page      by=[t=8.000 key=down] n=14 start=40.0 end=123.8 ms_eq=193 mono=True err=0.0
page      by=[t=9.000 wheel=-3] n=15 start=123.8 end=243.8 targets=163.8,203.8,243.8 ms_eq=217 mono=True err=0.0
page      by=[t=10.000 wheel=-1] n=5 start=243.8 end=272.1 targets=283.8
page      by=[t=10.095 wheel=1] n=15 start=275.9 end=243.8 targets=283.8,243.8 ms_eq=283 err=0.0
details   by=[t=12.400 key=down] n=14 start=92.0 end=184.0 ms_eq=195 mono=True err=0.0
（詳細頁再按 5 次下鍵，每次 +92，ms_eq=195～196）
```

| 驗收條件 | 結果 |
|---|---|
| 1. 設計文件 | `docs/design/UX-SMOOTH-SCROLL.md` 已合併（152 行） |
| 2. (1) 直向滾輪 1 格 | 184 ms 到 40.0，單調，誤差 0.0 |
| 2. (2) 橫向滾輪 1 次 | 201 ms 到 235.4（1 張），單調 |
| 2. (2) 右箭頭 1 次 | 400 ms 到 1412.4（1 頁），單調 |
| 2. (3) 下鍵讓焦點到畫面外的排 | 193 ms 到 123.8，單調 |
| 2. (4) 很快往下 3 格 | 目標 163.8 → 203.8 → 243.8，217 ms 到達，單調 |
| 2. (5) 動畫中往上 1 格 | 換目標時 pos=275.9，最高到 278.9，之後 271.0、264.2 往上，到 243.8。沒有跳到 283.8 |
| 2. (6) 詳細頁 | 每次 92（1 集），195～196 ms 到達，單調 |
| 2. (6) 字幕清單、(7) 其他 REQ 重跑 | platform 沒有重跑，結果見 PR #342 的內文 |
| 3. 單元測試 | `browse_scroll` 與 `browse` 的新測試都通過（見條件 5） |
| 4. 閒置 CPU | 引用 PR 的量測：改前改後都是 `cpu_avg=0.0% cpu_max=0.0%` |
| 5. build、test、clippy | 都通過。lib 824 passed，4 ignored，0 failed（前次 815）。`omniplay` 執行檔 24 passed。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-342.log` |
| 5. regress | `summary pass=16 diff=0`。`load_max` 是 22.17 |
| 5. PR 的 Actions | `linux` pass（3m17s），`windows` pass（1m39s） |
| log | `panic` 0 行。結束碼 124 是 platform 設的 `timeout` |
| 合併與 push | `MERGED PR #342 (UX-SMOOTH-SCROLL) as 0d871360; pushed main`。作者都是 `wusung` |
| 執行檔大小 | 前次 31162488 bytes，改後 31184264 bytes |

## 其他

- REQ-UX-003 寫箭頭「每次 300 ms 內完成」，REQ-UX-068 寫 300～500 ms。這個 PR 照 REQ-UX-068 用 400 ms。要統一時由 sa 修 REQ-UX-003（PR #342 已提出）。
- design-7 的 scratchpad 沒有 `target/`，不用清理。
