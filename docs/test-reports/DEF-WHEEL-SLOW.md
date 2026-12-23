# 測試報告：DEF-WHEEL-SLOW

- **Issue／PR：** issue #508，PR #509（head `ec9bf44c`）
- **Review：** 第 2 輪 PASS（head `ec9bf44c`）
- **合併 commit：** `1b4f098f`（`tools/issue.py merge 509`）
- **release 分支：** pick 到 `release/v0.13.0` 為 `9b52d0b2`，在 `v0.13.0-rc.2`
- **版號線：** v0.13.0 rc.2（pm `d08bbb4c` 判定進 0.13.0，目標任務行 `bd43d2d0`）
- **日期：** 2026-12-24

## 改動檔案（合併 commit 相對 main）

```
 docs/design/DEF-WHEEL-SLOW.md   |  61 ++++++++++++++++
 docs/design/UX-SMOOTH-SCROLL.md |   2 +
 src/browse.rs                   |  85 ++++++++++++----------
 src/browse_scroll.rs            | 153 +++++++++++++++++++++++++++++-----------
 4 files changed, 221 insertions(+), 80 deletions(-)
```

- 直向滾輪 1 格改成 120 points，200 ms 內停下，取消慣性。
- 滾輪不再印 `fling` log。
- 詳細頁 1 格仍是 1 集。

## 檢查程序

1. 合併前確認 PR head 是 `ec9bf44c`，最新 review 的 head 也是它。分支的基底是新歷史。
2. 用 `git merge-tree` 確認和 main、PR #512 都沒有衝突。
3. pm 把本任務加到目標任務行（`bd43d2d0`）後才合併。沒有用 `--force`。
4. 確認 PR 的 Actions 都通過。確認 `git log origin/main..main` 的作者都是 `wusung`。
5. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 509`。
6. 執行 `tools/release.py pick 0.13.0 1b4f098f ec48c62a`，再執行 `tools/release.py rc 0.13.0`。
7. 執行 `tools/regress.sh`。新版是合併後的執行檔，基準是 DEF-RELOGIN-DETAIL 的 regress。
8. 用 `browse --fake` 比對前一版（`b87609a4`）與新版。選設定檔後，滑鼠移到 640,500，滾輪往下 1 格。2 秒後再往下 5 格。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| build、test、clippy | `tools/issue.py merge 509`（platform-merge） | 都通過。合計 passed 1132＋30＝1162，failed 0。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-509.log` |
| 滾輪的單元測試 | 第 5 步的 log | 名稱有 `wheel` 的 24 個測試都是 `ok` |
| rc.2 | 第 6 步 | `v0.13.0-rc.2` @ `0c4e0dbc`，build／test PASS（1140＋30 passed） |
| regress | 第 7 步 | `summary pass=16 diff=0` |
| 假資料：1 格 | 第 8 步 | 前一版 `dy=100`，有 `fling v=275`。新版 `dy=120`，沒有 `fling` log |
| 假資料：5 格 | 第 8 步 | 前一版到 `scroll=600`，每格 1 行 `fling`。新版到 `scroll=720`，沒有 `fling` log |
| PR 的 Actions | `gh pr checks 509` | `linux` pass（7m46s），`windows` pass（5m28s） |
| 合併與 push | 同 build | `MERGED PR #509` 為 `1b4f098f`，已 push main。作者都是 `wusung`。issue #508 已關閉 |

## 其他

- 合併時 `lowload=0`（`load_max` 24.75）。build、test、clippy 仍然通過。
- PR 寫明 2 項和 REQ 不同：5 格間隔 33 ms 時 268 ms 停下，拖曳慣性中反向 217～333 ms 停下。2 項都超過 220 ms，由 pm 判定。
- 已刪除 worktree `../wt/DEF-WHEEL-SLOW-design-242/`，分支保留。worktree 中沒有追蹤的 4 個 regress 輸出檔，platform 移到暫存區後才刪除。
