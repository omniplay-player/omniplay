# 測試報告：UX-HOME-REFRESH

- **Issue／PR：** issue #527，PR #531（head `e91b7ebc`）
- **Review：** 第 3 輪 PASS（head `e91b7ebc`）
- **合併 commit：** `ca73e98f`（`tools/issue.py merge 531`）
- **版號線：** v0.17.0（pm 在 `019e9b2b` 列入目標任務）
- **日期：** 2026-12-24

## 改動檔案（合併 commit 相對 main）

```
 docs/design/UX-HOME-REFRESH.md             | 136 +++++++
 docs/design/UX-HOME-REFRESH/*.png          | 9 個圖檔
 src/bin/omniplay/commands/browse.rs        |  17 +
 src/browse.rs                              | 604 ++++++++++++++++++++++++++++-
 src/catalog.rs                             | 289 +++++++++++++-
 src/catalog_pinot.rs                       | 193 ++++++++-
 src/netdelay.rs                            |   7 +
 src/playreport.rs                          |  13 +-
 src/service.rs                             |  49 +++
 tests/fixtures/browse/config.json          |   3 +-
 18 files changed, 1297 insertions(+), 14 deletions(-)
```

- 播放回來後送 1 次 `UpdatePage`，依回應換排。到時間整頁重讀，播放中不重讀。
- Netflix 的「繼續觀看」用本機的停止位置更新。剛播的片子移到或插入第 1 位。Disney+ 不做。

## 檢查程序

1. 合併前確認 PR head 是 `e91b7ebc`，最新 review 的 head 也是它。用 `git merge-tree` 確認和 main 沒有衝突。
2. 本任務在 0.17.0 目標任務中（`019e9b2b`）。沒有用 `--force`。
3. 等 PR 的 Actions 通過。確認 `git log origin/main..main` 的作者都是 `wusung`。
4. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 531`。在 PR #536 之後合併。
5. 在合併 log 找本任務的測試（名稱含 `page_update`、`update_page`、`page_events`、`local_progress`、`page_refresh`、`page_timer`、`page_after_play`）。
6. 執行 `tools/regress.sh`。新版是合併後的執行檔，基準是 X1-WIN-PLAY-TEST 的 regress。
7. 用 `browse --fake` 比對前一版（`dda388dd`）與新版。腳本照 PR：選設定檔後按上鍵到主打區，再按播放。14 秒後按 `Esc`，回首頁後截圖。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| build、test、clippy | `tools/issue.py merge 531`（platform-merge） | 都通過。合計 passed 1182＋31＝1213，failed 0（前次 1194，多 19 個）。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-531.log` |
| 本任務的測試 | 第 5 步 | 19 個都是 `ok` |
| regress | 第 6 步 | `summary pass=16 diff=0` |
| 假資料：播放回來的 log | 第 7 步 | 2 版都有 `play end id=81005 via=Esc license released`。新版另有 `home progress local pos=11 watched=0 row=inserted` 與 `page update event=exit-player result=unchanged`，前一版沒有 |
| 假資料：首頁 | 第 7 步 | 前一版「繼續觀看」是 20/26，第 1 張是原本的第 1 張。新版是 21/27，剛播的片子插在第 1 張，有進度條 |
| PR 的 Actions | `gh pr checks 531` | `linux` pass（8m59s），`windows` pass（4m49s） |
| 合併與 push | 同 build | `MERGED PR #531` 為 `ca73e98f`，已 push main。作者都是 `wusung`。issue #527 已關閉 |

## 其他

- 合併時 `lowload=1`（`load_max` 17.94）。
- `UpdatePage` 與首頁事件的欄位名稱是推測，設計文件標 [不確定]。Netflix 的實際回應由 qa 實測（驗收 (10)）。
- PR 沒有附影集換集、跳到看完的視窗截圖。這 2 項只有單元測試涵蓋。
- 已刪除 worktree `../wt/UX-HOME-REFRESH-design-249/`，分支保留。
