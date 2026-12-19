# 測試報告：DEF-DIALOG-SPEED

- **Issue／PR：** issue #397，PR #398（head `2624453a`，第 2 次 review）
- **Review：** PASS（issue #397 lead 留言）
- **合併 commit：** `4cbe0f89`（`tools/issue.py merge 398`）
- **版號線：** v0.6.0（pm 在 `698ccfe6` 加進目標任務）
- **日期：** 2026-12-20

## 改動檔案（合併 commit 相對 main）

```
 docs/design/DEF-CARD-HOVER-JANK.md |  97 +++++++++++++-
 src/browse.rs                      |  97 ++++++++++----
 src/browse_home.rs                 | 266 ++++++++++++++++++++++++++++++++++---
```

卡片的展開改成 200 ms（原本 300 ms），曲線是 ease-out cubic，先快後慢。收回也有動畫，時間與曲線和展開相同。開始展開前的最後 50 ms 每格重畫，所以開始展開的那 1 格對齊畫面更新。收回中滑鼠回到同 1 張卡片時，從目前的大小繼續展開。`NFVIEW_UI_LAYOUT=1` 時，每 1 格印 `[ui] card grow` 行。

## 檢查程序

1. 合併前確認 PR head 是 `2624453a`，分支的基底是新歷史（`c895a66` 是它的祖先）。`git merge-tree` 對 main 沒有衝突。
2. 確認任務已在 `docs/releases/next.md` 的 0.6.0 目標任務（`698ccfe6`）。
3. 等 PR 的 Actions（`linux`、`windows`）都通過。
4. 合併前確認 `git log origin/main..main` 的作者都是 `wusung`。
5. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 398`。
6. 從 `../wt/platform-merge` 複製執行檔。它的 `src`、`tests`、`Cargo.*` 和合併 commit 相同。
7. 用新執行檔執行 `browse --fake` 1 次，重做 REQ-UX-004 的「展開的速度」(a)～(e)。
   - 指令加主 tree 的 `tools/headless.sh`，設 `NFVIEW_UI_LAYOUT=1` 與 `OMNIPLAY_NO_AUDIO=1`。
   - 用暫時的 `HOME` 與 4 個 XDG 變數，假資料是 `tests/fixtures/browse`。
   - 選設定檔後，滑鼠移到第 1 排第 2 張的中央（`398,550`）。停 1.5 s 後移到 `640,150`。每 4 s 1 次，共 8 次。
   - 用 `[ui] card grow` 行計算。海報寬 227.4，1.3 倍是 295.6。
8. 用 `tools/regress.sh` 比較新執行檔與前次結果（DEF-WHEEL-INERTIA 合併後）。

只用假資料。platform 沒有送服務的請求。

## 結果

第 7 步：

| 次 | (a) 1.3 倍（ms） | (b) 完全展開（ms） | (d) 展開的最大間隔（ms） | (c) `w` 每 ms 增加量（第 1→最後） | (c) 相鄰比的最大值 | (e) 收回完成（ms） | 收回的最大間隔（ms） |
|---|---|---|---|---|---|---|---|
| 1 | 66.8 | 200.5 | 17.3 | 1.57→0.006 | 0.832 | 184.3 | 17.4 |
| 2 | 66.7 | 200.3 | 17.0 | 1.57→0.006 | 0.833 | 184.4 | 17.5 |
| 3 | 66.8 | 200.1 | 16.9 | 1.57→0.006 | 0.833 | 200.7 | 17.5 |
| 4 | 66.6 | 200.1 | 17.9 | 1.57→0.006 | 0.830 | 200.5 | 17.0 |
| 5 | 66.8 | 200.1 | 16.8 | 1.57→0.006 | 0.826 | 200.3 | 16.9 |
| 6 | 66.6 | 200.4 | 17.0 | 1.57→0.006 | 0.831 | 200.5 | 16.9 |
| 7 | 66.7 | 200.1 | 16.9 | 1.57→0.006 | 0.835 | 199.9 | 22.6 |
| 8 | 66.5 | 199.9 | 16.8 | 1.57→0.006 | 0.832 | 200.1 | 16.8 |

判讀：

- (a)：8 次都在 66.8 ms 以內到 1.3 倍，條件是 ≤ 100 ms。
- (b)：8 次都在 200.5 ms 以內完全展開，條件是 ≤ 250 ms。
- (c)：16 段的 `t` 與 `alpha` 都單調，`|alpha − t|` 最大 0.000。相鄰比最大 0.835，條件是 ≤ 1.10，先快後慢。
- (d)：展開的最大間隔是 17.9 ms，條件是 ≤ 25 ms。
- (e)：收回在 200.7 ms 以內完成，條件是 ≤ 250 ms，`t` 不增加。第 7 次收回的最大間隔是 22.6 ms。REQ 只限制展開的間隔。
- 開始延遲 `wait_ms` 是 402～415 ms。`card open full` 的 `ms=` 是 552～565。
- 8 次中，目前集的請求只有 1 次（同 1 張卡片）。

| 驗收條件 | 指令或步驟 | 結果 |
|---|---|---|
| 1. REQ-UX-004 (a)～(e) | 第 7 步 | 見上表。結束碼 0，`panic` 0 行 |
| 1. 點選門檻與 50 ms 截圖 | 引用 PR #398 的內文 | 通過。platform 沒有重做 |
| 2. 原有驗收與 DEF-CARD-HOVER-JANK、DEF-CARD-CLICK-THROUGH | 引用 PR #398 的內文 | 通過。platform 沒有重做 |
| 單元測試 | `cargo test` | `card_grow_curve`、`card_grow_width_and_opacity`、`card_closes_with_the_curve`、`card_reopens_from_its_size`、`card_grow_log_line` 都是 ok |
| 3. build、test、clippy | `tools/issue.py merge 398`（platform-merge） | 都通過。lib 909 passed，4 ignored，0 failed（前次 902）。`omniplay` 執行檔 24 passed。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-398.log` |
| 3. PR 的 Actions | `gh pr checks 398` | `linux` pass（3m15s），`windows` pass（2m3s） |
| regress | 第 8 步 | `summary pass=16 diff=0`。`load_max` 是 8.92 |
| 合併與 push | 同條件 3 | `MERGED PR #398 (DEF-DIALOG-SPEED) as 4cbe0f89; pushed main`。作者都是 `wusung` |
| 執行檔大小 | `ls -l` | 前次 31330792 bytes，改後 31374680 bytes |

## 其他

- qa：REQ-UX-004 (a)～(e)、點選門檻（`t` 0.97 不開、≥ 0.98 開）、50 ms 截圖，用 `browse --fake` headless 實測，不需要帳號。
- design-202 的 worktree 已刪除（分支保留）。它的 scratchpad 沒有 build 產物，不用清理。

## Redo：點選以放開那格判定（PR #399）

- **Issue／PR：** issue #397，PR #399（分支 `DEF-DIALOG-SPEED-redo`，head `c9e06304`）
- **Review：** PASS（issue #397 lead 留言）
- **合併 commit：** `763c8abc`（`tools/issue.py merge 399`）
- **版號線：** v0.6.0。任務已在目標任務（`698ccfe6`）

```
 docs/design/DEF-CARD-HOVER-JANK.md | 15 ++++++--
 src/browse_home.rs                 | 71 ++++++++++++++++++++++++++++++--------
```

qa 的 FAIL：按下在 `t` < 0.98、放開在 `t` ≥ 0.98 的點選沒有反應。原因是 egui 只把點選給按下那格記下的元件，而卡片框在 0.98 那格換了 `Sense` 與 id。

修法：

- 卡片框從開始展開就用 `Sense::click`，id 固定。
- 點選在放開那格判定：`t` ≥ 0.98 時開詳細頁，或做按鈕的動作。`t` < 0.98 時印 `card click eaten`。
- 另修 `bar_details_highlight` 測試（只改測試）。

檢查程序：

1. 合併前確認 PR head 是 `c9e06304`，分支的基底是新歷史。`git merge-tree` 對 main 沒有衝突。
2. 等 PR 的 Actions（`linux`、`windows`）都通過。
3. 合併前確認 `git log origin/main..main` 的作者都是 `wusung`。
4. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 399`。
5. 從 `../wt/platform-merge` 複製執行檔，確認 `src`、`tests`、`Cargo.*` 和合併 commit 相同。
6. 用新執行檔執行 `browse --fake` 10 次，條件同第 7 步。腳本是 `1.0:key=enter;3.0:hover=398,550;<時間>:tap=398,550;5.0:key=q`，每次換 `tap` 的時間。
7. 用 `tools/regress.sh` 比較新執行檔與前次結果（PR #398 合併後）。

第 6 步的點選（時間從 `card open start` 算起）：

| `tap`（開始後） | 次數 | 結果 |
|---|---|---|
| 51 ms | 1 | `card click eaten ... grow=0.88` |
| 67 ms | 2 | `card click eaten ... grow=0.93` |
| 100 ms | 2 | `card close via=click`，`page=details open id=81145` |
| 116 ms | 1 | 同上 |
| 133 ms | 2 | 同上 |
| 150 ms | 1 | 同上 |
| 183 ms | 1 | 同上 |

判讀：

- 100 ms 是 qa 表中沒有反應的情況。這時按下那格的 `t` 是 0.963，放開那格是 0.984。2 次都開了詳細頁。
- 10 次點選都有 1 行結果：eaten 3 次，開詳細頁 7 次，沒有反應 0 次。
- 10 次都正常結束（`quit via`），`panic` 0 行。

| 驗收條件 | 結果 |
|---|---|
| 點選門檻 | 見上表 |
| (a)～(e) 抽 1 次重測 | 1.3 倍 66.8 ms，完全展開 200.0 ms，展開的最大間隔 16.8 ms，相鄰比的最大值 0.836，`|alpha − t|` 0.000。和第 1 步相同，沒有變差 |
| 單元測試 | `card_click_by_release_frame`、`bar_details_highlight` 都是 ok |
| build、test、clippy | 都通過。lib 910 passed，4 ignored，0 failed（前次 909）。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-399.log` |
| PR 的 Actions | `linux` pass（3m10s），`windows` pass（1m38s） |
| regress | `summary pass=16 diff=0`。`load_max` 是 15.04 |
| 合併與 push | `MERGED PR #399 (DEF-DIALOG-SPEED-redo) as 763c8abc; pushed main`。作者都是 `wusung` |
| 執行檔大小 | 前次 31374680 bytes，改後 31373888 bytes |

qa：重做 `docs/qa/DEF-DIALOG-SPEED.md` 的點選門檻表（24 次），(a)～(e) 抽 1 次重測。

design-203 的 worktree 已刪除（分支保留）。它的 scratchpad 沒有 build 產物，不用清理。
