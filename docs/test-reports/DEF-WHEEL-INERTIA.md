# 測試報告：DEF-WHEEL-INERTIA

- **Issue／PR：** issue #395，PR #396（head `50178100`）
- **Review：** PASS（issue #395 lead 留言）
- **合併 commit：** `794b5119`（`tools/issue.py merge 396`）
- **版號線：** v0.6.0（pm 在 `46828c92` 加進目標任務）
- **日期：** 2026-12-20

## 改動檔案（合併 commit 相對 main）

```
 docs/design/UX-FLICK-SCROLL.md  |   6 +-
 docs/design/UX-SMOOTH-SCROLL.md | 120 ++++++++++++++++-
 docs/usage.md                   |  18 ++-
 src/browse.rs                   | 255 +++++++++++++++++++++++++++--------
 src/browse_scroll.rs            | 290 ++++++++++++++++++++++++++++++++++++++--
```

直向滾輪改成有慣性的捲動，決定 130。

- 1 格移動 100 px，`WHEEL_DEC` 是 400 px/s²。1 格約 0.74 s 停下。
- 連續滾動時速度累加，上限是 2500 px/s。
- 詳細頁的直向滾輪改成捲動集數清單，焦點不跟著移動，規則和拖曳相同。`docs/usage.md` 也一起改了。
- 橫向滾輪不變。

## 檢查程序

1. 合併前確認 PR head 是 `50178100`，分支的基底是新歷史（`c895a66` 是它的祖先）。`git merge-tree` 對 main 沒有衝突。
2. 確認任務已在 `docs/releases/next.md` 的 0.6.0 目標任務（`46828c92`）。
3. 等 PR 的 Actions（`linux`、`windows`）都通過。
4. 合併前確認 `git log origin/main..main` 的作者都是 `wusung`。
5. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 396`。
6. 從 `../wt/platform-merge` 複製執行檔。它的 `src`、`tests`、`Cargo.*` 和合併 commit 相同。
7. 用新執行檔執行 `browse --fake` 2 次，重做 REQ-UX-069 (12) 的 (a)、(b)、(c)、(h)。
   - 指令加主 tree 的 `tools/headless.sh`，設 `NFVIEW_UI_LAYOUT=1` 與 `OMNIPLAY_NO_AUDIO=1`。
   - 用暫時的 `HOME` 與 4 個 XDG 變數，假資料是 `tests/fixtures/browse`。
   - 第 1 次的腳本：
     - t=4 往下 1 格。
     - t=6.000 起每 33 ms 往下 1 格，共 5 格。
     - t=12.000 起同樣往下 5 格，t=12.4 往上 1 格。
   - 第 2 次的腳本：t=13 `hwheel=-5`，t=15 `hwheel=-1`。
   - 用相鄰的 `[ui] scroll` 行計算速度與加速度。
8. 用 `tools/regress.sh` 比較新執行檔與前次結果（DEF-WHEEL-SMOOTH 合併後）。

只用假資料。platform 沒有送服務的請求。

## 結果

第 7 步：

| 項目 | 移動 | 停下 | 最大速度 | 最大加速度 | 判讀 |
|---|---|---|---|---|---|
| (a) 1 格 | 0 → 100.00，45 行 | 730.96 ms | 257 px/s | 5055 px/s² | `fling v=275 src=wheel`，單調，誤差 0.00 |
| (b) 5 格、33 ms | 100 → 600.00，99 行 | 1646.87 ms | 581 px/s | 5477 px/s² | `fling v` 是 275、387、469、537、595，單調，誤差 0.00 |
| (c) 往下 5 格後往上 1 格 | 600 → 最遠 814.49 → 715.30 | 1231.22 ms | 581 px/s | 6522 px/s² | 速度反向 1 次。停下的位置是最遠點往回 99.19 px |
| (h) 橫向滾輪 | `scroll row` 0 → 235.40、235.40 → 470.80 | 199.92 ms、198.11 ms | — | — | 單調，沒有 `fling` 行 |

PR 的 (a)～(c) 是 742.79 ms、1662.6 ms，最大加速度 5355、5236、6531 px/s²，和上表接近。

| 驗收條件 | 指令或步驟 | 結果 |
|---|---|---|
| 1. (12) (a)、(b)、(c)、(h) | 第 7 步 | 見上表。結束碼都是 0，`panic` 0 行 |
| 1. (12) (d)～(g) | 引用 PR #396 的內文 | 頁底、頁頂、詳細頁、撥動中加 1 格都通過。platform 沒有重做 |
| 2. REQ-UX-069 (1)～(9)、REQ-UX-068 的重跑 | 引用 PR #396 的內文 | 都通過。platform 沒有重做 |
| 3. build、test、clippy | `tools/issue.py merge 396`（platform-merge） | 都通過。lib 902 passed，4 ignored，0 failed（前次 894）。`omniplay` 執行檔 24 passed。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-396.log` |
| 3. PR 的 Actions | `gh pr checks 396` | `linux` pass（3m12s），`windows` pass（1m40s） |
| regress | 第 8 步 | `summary pass=16 diff=0`。`load_max` 是 45.93 |
| 合併與 push | 同條件 3 | `MERGED PR #396 (DEF-WHEEL-INERTIA) as 794b5119; pushed main`。作者都是 `wusung` |
| 執行檔大小 | `ls -l` | 前次 31326808 bytes，改後 31330792 bytes |

## 其他

- qa：REQ-UX-069 (12) (a)～(h) 用 `browse --fake` headless 實測，不需要帳號。
- 手感參數（1 格 100 px、`WHEEL_DEC`）由 lead 安排使用者試用，依回饋另開小任務。
- design-201 的 worktree 已刪除（分支保留）。它的 scratchpad 沒有 build 產物，不用清理。
