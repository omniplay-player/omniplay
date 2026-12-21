# 測試報告：DEF-CARD-CLICK-THROUGH

- **Issue／PR：** issue #385，PR #386（head `96ada28c`）
- **Review：** PASS（issue #385 lead 留言）
- **合併 commit：** `6a3efdfe`（`tools/issue.py merge 386`）
- **版號線：** v0.6.0（pm 在 `81e986be` 加進目標任務）
- **日期：** 2026-12-19

## 改動檔案（合併 commit 相對 main）

```
 docs/design/DEF-CARD-CLICK-THROUGH.md | 42 ++++++++++++++++++++++++++
 src/browse.rs                         | 16 ++++++++++
 src/browse_home.rs                    | 57 ++++++++++++++++++++++++++++++++++-
```

卡片展開中，點選落在卡片外框內時，丟掉這次點選，log 印 `card click eaten ...`。點選不再穿過卡片，打開下方海報的詳細頁。外框外的點選照原本處理。

## 檢查程序

1. 合併前確認 PR head 是 `96ada28c`，分支的基底是新歷史（`c895a66` 是它的祖先）。`git merge-tree` 對 main 沒有衝突。PR 的 Actions（`linux`、`windows`）都通過。
2. 確認任務已在 `docs/releases/next.md` 的 0.6.0 目標任務（`81e986be`）。
3. 合併前確認 `git log origin/main..main` 的作者都是 `wusung`。
4. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 386`。
5. 從 `../wt/platform-merge` 複製執行檔。它的 `src`、`tests`、`Cargo.*` 和合併 commit 相同。
6. 用新執行檔執行 `browse --fake` 4 次，重做 PR 的點選位置。
   - 指令加主 tree 的 `tools/headless.sh`，設 `NFVIEW_UI_LAYOUT=1` 與 `OMNIPLAY_NO_AUDIO=1`。
   - 用暫時的 `HOME` 與 4 個 XDG 變數，假資料是 `tests/fixtures/browse`，視窗 1280×720。
   - 腳本開頭是 `1:key=enter;3:hover=400,550;3.05:hover=401,550`，展開第 0 排第 1 張（81145）。
   - 約 t=3.56 點選 1 次，位置見下表。
7. 用 `tools/regress.sh` 比較新執行檔與前次結果（DEF-SEEK-SHRINK 合併後）。

只用假資料。platform 沒有送服務的請求。

## 結果

第 6 步的點選：

| 點選（展開中） | log | 判讀 |
|---|---|---|
| 277,616（播放鈕的位置） | `card click eaten row=0 col=1 id=81145 at=277,616 grow=0.72` | 沒有打開詳細頁 |
| 279,550（2 張海報的交界） | `card click eaten ... at=279,550 grow=0.67` | 沒有打開詳細頁 |
| 265,560（疊在第 0 張海報上） | `card click eaten ... at=265,560 grow=0.72` | 沒有打開詳細頁 |
| 800,550（外框外） | `card close ... via=leave`，`page=details open id=81065 kind=movie` | 照原本處理 |

第 1 次在完全展開後（t=4.5）再點播放鈕 260,589：

```
[browse] t=4.543 card close row=0 col=1 id=81145 via=click
[browse] t=4.543 card play id=81145
[browse] t=4.543 page=details open id=81145 kind=show
[browse] t=6.068 playing id=95145000 title=81145 start_ms=521 attempt=1
[browse] t=9.013 page=details back from play id=81145 season=0 episode=0
```

完全展開後，播放鈕照常播放。這次執行最後到 30 s 的時限才結束（`interrupted; closing`），原因是腳本 t=9 的 `q` 在播放結束時送出。這是腳本時間的問題，和本任務無關。其他 3 次的結束碼是 0。4 次的 `panic` 都是 0 行。

| 驗收條件 | 指令或步驟 | 結果 |
|---|---|---|
| 單元測試 | `cargo test` | `card_click_while_growing` 是 ok |
| headless 點選 | 第 6 步 | 見上方 |
| build、test、clippy | `tools/issue.py merge 386`（platform-merge） | 都通過。lib 888 passed，4 ignored，0 failed（前次 887）。`omniplay` 執行檔 24 passed。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-386.log` |
| regress | 第 7 步 | `summary pass=16 diff=0`。`load_max` 是 9.85 |
| PR 的 Actions | `gh pr checks 386` | `linux` pass（3m22s），`windows` pass（1m39s） |
| 合併與 push | 同上 | `MERGED PR #386 (DEF-CARD-CLICK-THROUGH) as 6a3efdfe; pushed main`。作者都是 `wusung` |

## 其他

- qa 用 headless 加假資料重做 PR 的點選位置，不需要帳號。
- design-196 的 worktree 已刪除（分支保留）。它的 scratchpad 沒有 build 產物，不用清理。
