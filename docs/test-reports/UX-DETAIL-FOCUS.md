# 測試報告：UX-DETAIL-FOCUS

- **Issue／PR：** issue #433，PR #435（head `5633374e`）
- **Review：** PASS（PR #435 的 review，head `5633374e`）
- **合併 commit：** `6210dc82`（`tools/issue.py merge 435`）
- **版號線：** v0.8.0（0.7.0 切線後合併）
- **日期：** 2026-12-22

## 改動檔案（合併 commit 相對 main）

```
 docs/design/UX-DETAIL-FOCUS.md |  92 +++++++++++++++++++++++++++++++++++++++++
 docs/usage.md                  |   7 ++++
 src/browse_details.rs          | 113 ++++++++++++++++++++++++++++++++++++++++++++++-----
 src/theme.rs                   |  19 ++++++---
```

- 詳細頁的焦點框改成白色粗 2（REQ-STY-010 (3)），和首頁相同。
- 形狀照元素：播放鍵圓角方框、我的清單圓圈、「更多」小方框、集的列、預告項目。
- layout 行加 `ring_at=` 與 `ring=`。

## 檢查程序

1. 合併前確認 PR head 是 `5633374e`，最新 review 的 head 也是它。分支的基底是新歷史（`c895a66` 是它的祖先）。`git merge-tree` 對 main 沒有衝突。
2. 0.7.0 已切線（`release/v0.7.0` @ `db917099`），本任務是 0.8.0。pm 的切線交接單列了合併順序。
3. 確認 PR 的 Actions（`linux`、`windows`）都通過。
4. 合併前確認 `git log origin/main..main` 的作者都是 `wusung`。
5. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 435`。沒有用 `--force`。 在 #432 之後合併。
6. 從 `../wt/platform-merge` 複製執行檔。它的 `src`、`tests`、`cdm`、`Cargo.*` 和合併 commit 相同。
7. 用新執行檔執行 `browse --fake tests/fixtures/browse`，視窗 1280×720。
   - 指令加主 tree 的 `tools/headless.sh`，設 `NFVIEW_UI_LAYOUT=1` 與 `OMNIPLAY_NO_AUDIO=1`。
   - 用暫時的 `HOME` 與 4 個 XDG 變數。
   - 開「詳細頁測試影集 看到第 3 集」（89203）。
   - 按 `Tab` 2 次，再按 `↓` 2 次，每次截圖。
8. 用 `tools/regress.sh` 比較新執行檔與前次結果（UX-DETAIL-HERO 合併後）。

只用假資料與公開測試內容。platform 沒有送服務的請求。

## 結果

第 7 步（`ring_at` 行）：

- `Tab`：`ring_at=mylist:357,519,48,48:round ring=2:ffffffff`。
- 播放鍵：`ring_at=play:225,518,134,50:7 ring=2:ffffffff`。
- `↓`：`ring_at=play:…;episode:214,552,853,136:4 ring=2:ffffffff`（集的列也有框）。
- 所有的 `ring=` 都是 `2:ffffffff`（白色，粗 2）。

| 驗收條件 | 指令或步驟 | 結果 |
|---|---|---|
| 1. REQ-STY-010 (3) | 第 7 步，單元測試 `focus_rings_white_in_shape` | 白色粗 2，形狀照元素 |
| 2. 首頁的焦點不變 | regress | 見 regress 列 |
| build、test、clippy | `tools/issue.py merge 435`（platform-merge） | 都通過。合計 passed 1029＋24＝1053（前次 1052），failed 0。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-435.log` |
| PR 的 Actions | `gh pr checks 435` | `linux` pass（2m52s），`windows` pass（2m8s） |
| regress | 第 8 步 | `summary pass=16 diff=0`，`load_max` 是 9.58，`lowload=1`（`--max 99 --hold 1`，決定 79） |
| 合併與 push | 同 build | `MERGED PR #435` 為 `6210dc82`，已 push main。作者都是 `wusung`。issue #433 已關閉 |
| 執行檔大小 | `stat` | 31931648 bytes → 31961720 bytes |

## 其他

- 決定 145 補充 3：窄版捲到中間時，圓形 X 會蓋住選集卡片的角標。本任務不修，等 qa 的網頁觀察。
- worktree 已刪除，分支保留。scratchpad 的 build 產物已刪除。
