# 測試報告：UX-ROW-PREFETCH

- **Issue／PR：** issue #360，PR #364（head `807d8c5c`）
- **Review：** PASS（issue #360 lead 留言）
- **合併 commit：** `45426be6`（`tools/issue.py merge 364`）
- **版號線：** v0.6.0
- **日期：** 2026-12-18

## 改動檔案（合併 commit 相對 main）

```
 docs/usage.md                              |  19 +-
 src/browse.rs                              | 388 +++++++++++++++++++++++++----
 src/browse_home.rs                         |  10 +-
 tests/fixtures/browse/gen-long-row.py      |  51 ++++
 tests/fixtures/browse/home.json            | 186 ++++++++++++++
 tests/fixtures/browse/titles-long-row.json |  32 +++
```

排往右捲到剩 2 個畫面以內時，提前載入下一批（REQ-BRW-013）。判斷用捲動的目標位置。排的請求合計最多 2 個，同一排最多 1 個。下一批到達時，畫面不動。假資料加 1 排「長排測試」（180 張，虛構片名）。

## 檢查程序

1. 合併前確認 PR head 是 `807d8c5c`，分支的基底是新歷史（`c895a66` 是它的祖先）。`git merge-tree` 對 main 沒有衝突。
2. 確認 `docs/releases/next.md` 的 0.6.0 目標任務有 UX-ROW-PREFETCH。
3. 等 PR 的 Actions（`linux`、`windows`）都通過。
4. 合併前確認 `git log origin/main..main` 的作者都是 `wusung`。
5. 合併經 `tools/lowload.sh --max 20 --hold 30` 等負載降下來，再執行 `tools/issue.py merge 364`。
6. 從 `../wt/platform-merge` 複製執行檔。它的 `src`、`tests`、`Cargo.*` 和合併 commit 相同。
7. 用新執行檔執行 `browse --fake` 2 次。指令加主 tree 的 `tools/headless.sh`，設 `NFVIEW_UI_LAYOUT=1` 與 `OMNIPLAY_NO_AUDIO=1`，用暫時的 `HOME` 與 4 個 XDG 變數。假資料是 `tests/fixtures/browse`，視窗 1280x720：
   - (10)：`1:key=enter`，下鍵 8 次移到第 8 排，再從 t=6 起每 200 ms 按 1 次右鍵，共 185 次。
   - (12)：`1:key=enter`，直向滾輪 `wheel=-10` 20 次，再 `wheel=10` 20 次，間隔 300 ms。
8. 用 Python 比對每行 `loaded` 與前一行焦點的欄。
9. 用 `tools/regress.sh` 比較新執行檔與前次結果（DEF-NF-PINOT-GATE 合併後）。

只用假資料。platform 沒有送服務的請求。

## 結果

REQ-BRW-013：

| 條件 | 方法 | 結果 |
|---|---|---|
| (1)～(6) | `cargo test` | `prefetch_decision`、`prefetch_model_once_per_row`、`prefetch_two_requests_at_once`、`prefetch_fling_target`、`prefetch_arrival_keeps_view`、`prefetch_not_for_rows_passed` 都是 ok |
| (8) 同排 1 次 1 個請求 | 第 7 步 (10) | `row=8` 有 4 次 `request`（`from=20`、`65`、`110`、`155`，都是 `ahead=9`），每次 `request` 之後先有同排的 `loaded`。180 = 20 + 45 + 45 + 45 + 25 |
| (9) 到達時畫面不動 | 第 8 步 | 4 次 `loaded` 的 `col` 和前一行焦點相同（12、57、102、147），`left` 是 8、53、98、143 |
| (10) 右鍵每 200 ms | 第 7 步 (10) | `loaded` 的 `ms` 是 516～517。沒有 `end wait`。最後 `focus row=8 col=179`（第 180 張） |
| (12) 只用直向滾輪 | 第 7 步 (12) | `top` 從 0 到 11 再回到 0，log 沒有 `request` |
| (7)、(10) 滾輪與拖曳、(11) | 引用 | platform 沒有重跑。這些項目要另外加網路延遲，結果見 PR #364 的內文 |

| 驗收條件 | 結果 |
|---|---|
| 1. REQ-BRW-013 | 見上表。2 次執行的結束碼都是 124（platform 設的 `timeout`），`panic` 0 行 |
| 2. build、test、clippy | 都通過。lib 871 passed，4 ignored，0 failed（前次 865）。`omniplay` 執行檔 24 passed。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-364.log` |
| 2. regress | `summary pass=16 diff=0`。`load_max` 是 4.29 |
| 2. PR 的 Actions | `linux` pass（3m29s），`windows` pass（2m7s） |
| 合併與 push | `MERGED PR #364 (UX-ROW-PREFETCH) as 45426be6; pushed main`。作者都是 `wusung` |
| 執行檔大小 | 前次 31273856 bytes，改後 31270568 bytes |

## 其他

- PR 寫 (8) 的請求數是 4 次，不是 REQ 寫的 3 次。原因是首頁每排先給 20 張。
- swe-183 的 worktree 已刪除（分支保留）。它的 scratchpad 沒有 build 產物，不用清理。
