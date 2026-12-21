# 測試報告：UX-TRAILER-BTN

- **Issue／PR：** issue #387，PR #388（head `d5751182`，第 3 輪 review）
- **Review：** PASS（issue #387 lead 留言）
- **合併 commit：** `a2958f67`（`tools/issue.py merge 388`）
- **版號線：** v0.7.0（`docs/releases/next.md` 的 0.7.0 目標任務）
- **日期：** 2026-12-21

## 改動檔案（合併 commit 相對 main）

```
 docs/catalog/api.md                          |  62 ++
 docs/usage.md                                |  45 +-
 src/bin/omniplay/commands/browse.rs          |  66 ++-
 src/browse.rs                                | 175 ++++--
 src/browse_details.rs                        |  60 +-
 src/catalog.rs                               |  25 +-
 src/disney_catalog.rs                        |   3 +-
 src/engine.rs                                | 314 +++++++++--
 src/lib.rs                                   |   1 +
 src/msl.rs                                   |  64 ++-
 src/netflix.rs                               |  15 +
 src/nfsource.rs                              |   7 +
 src/theme.rs                                 |  18 +
 src/trailer.rs                               | 811 +++++++++++++++++++++++++++
 src/ui.rs                                    |  17 +-
 tests/fixtures/browse/titles-ux-trailer.json |  10 +
```

詳細頁的「預告及更多資訊」區塊（REQ-UX-072）：

- 預告 id 來自 Falcor 詳細頁請求的 `promoVideo`。請求的種類與次數不變。Disney+ 沒有預告 id，不顯示區塊。
- 點項目，或用 `Tab` 移到項目再按 `Enter`，播放預告。播完、返回、`Esc` 都回到同一個詳細頁，焦點在預告項目。
- manifest 與 init segment 都沒有加密訊號時，影片用 libav 解碼，不取 license。有任何 1 個訊號時，走 CDM 路徑。
- 播預告時不送進度回報，沒有下一集與選集清單。

## 檢查程序

1. 合併前確認 PR head 是 `d5751182`，最新 review 的 head 也是它。分支的基底是新歷史（`c895a66` 是它的祖先）。`git merge-tree` 對 main 沒有衝突。
2. 確認任務在 `docs/releases/next.md` 的 0.7.0 目標任務。
3. 確認 PR 的 Actions（`linux`、`windows`）都通過。
4. 合併前確認 `git log origin/main..main` 的作者都是 `wusung`。
5. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 388`。
6. 從 `../wt/platform-merge` 複製執行檔。它的 `src`、`tests`、`Cargo.*` 和合併 commit 相同。
7. 用新執行檔執行 `browse --fake tests/fixtures/browse` 4 次。
   - 指令加主 tree 的 `tools/headless.sh`，設 `NFVIEW_UI_LAYOUT=1` 與 `OMNIPLAY_NO_AUDIO=1`。
   - 用暫時的 `HOME` 與 4 個 XDG 變數。
   - 每次搜尋測試片的完整片名，開詳細頁：`2:key=enter;4:key=slash;5:text=<片名>;7:key=enter;8:key=enter`。
   - t1：89401（不加密），`Tab` 2 次，`Enter`，播到結尾。
   - t2：89402（有加密），`Tab` 2 次，`Enter`，第 30 秒按 `Esc`。
   - t3：89403（沒有預告），`Tab` 3 次。
   - t4：89401，點預告項目 `tap=293,558`，第 20 秒按 `Esc`。
8. 用 `tools/regress.sh` 比較新執行檔與前次結果（UX-CONTEXT-MENU-BROWSE 合併後）。

只用假資料與公開測試內容（不加密的是 Angel One，有加密的是 Sintel）。platform 沒有送 Netflix 或 Disney+ 的請求。

## 結果

第 7 步：

| 測試 | log（摘要） |
|---|---|
| t1 不加密，`Enter`，播到結尾 | `detail trailer=yes`，`item=172,476,242,165`。`details focus=trailer`。`trailer start`、`loading show kind=play`、`[trailer] clear`、`[video] path=libav scheme=clear`。`trailer ended pos=59.960`，`play end id=trailer via=ended no license`，`trailer end reason=eof`，`page=details back from trailer id=89401 focus=trailer` |
| t2 有加密，`Esc` | `[trailer] encrypted`，`license request id=trailer`，`[video] path=cdm scheme=cenc`。`play end id=trailer via=Esc license released`，再 `trailer end reason=back`，回到詳細頁，`focus=trailer` |
| t3 沒有預告 | `detail trailer=no`，`section=no item=-`。`Tab` 只在播放鍵與我的清單之間切換 |
| t4 點選，`Esc` | `trailer start`、`loading show kind=play`、`[trailer] clear`、`path=libav`。`play end ... via=Esc no license`，`trailer end reason=back`，`focus=trailer` |

- t1、t2、t4 的 log 都沒有 `[events]` 行，也沒有預告 id。
- t1 的 `play end` 與回到詳細頁在同一個時間（t=74.408）。
- 截圖：詳細頁的資訊區下面有「預告及更多資訊」與 1 個「預告片」項目。上方按鈕列只有播放鍵與加入清單。播預告的畫面沒有下一集的按鈕與選集清單。回到詳細頁時，預告項目有焦點框。

| 驗收條件 | 指令或步驟 | 結果 |
|---|---|---|
| (1) 有、沒有預告 | t1、t3 | `detail trailer=yes`／`no`。沒有預告時沒有區塊，按鈕列沒有預告按鈕 |
| (2) 請求的種類與次數 | 單元測試 | platform 沒有另外比對請求 log。Falcor 欄位清單的測試是 ok |
| (3) 不加密的預告 | t1 | 順序正確，沒有 license。`reason=eof`，回到詳細頁，焦點在預告項目 |
| (3b) 有加密的預告 | t2 | `[trailer] encrypted`、license 取得、CDM 路徑。`license released` 在 `trailer end` 之前 |
| (4) 播放中按 `Esc` | t2、t4 | `reason=back`，其他和 (3) 相同 |
| (5) `Enter` 和點選相同 | t1、t4 | 2 種的 log 相同 |
| (6) 不送進度回報 | t1、t2、t4 | `[events]` 0 行 |
| (7) 沒有下一集與選集 | t1 截圖 | 沒有 |
| (8) Netflix 與 Disney+ | — | 由 qa 用租約實測 |
| build、test、clippy | `tools/issue.py merge 388`（platform-merge） | 都通過。passed 978，failed 0，ignored 4（前次 962）。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-388.log` |
| PR 的 Actions | `gh pr checks 388` | `linux` pass（3m5s），`windows` pass（1m52s） |
| regress | 第 8 步 | `summary pass=16 diff=0`，`load_max` 是 8.71，`lowload=1` |
| 合併與 push | 同上 | `MERGED PR #388 (UX-TRAILER-BTN) as a2958f67; pushed main`。作者都是 `wusung` |
| 執行檔大小 | `stat` | 前次 31482600 bytes，改後 31594776 bytes |

## 其他

- 已知問題（PR 已寫明）：視窗高度 720 時，影集的預告項目超出視窗下緣約 55 px。lead 決定交下一個詳細頁任務。
- qa 的 Netflix 實測要確認的事（PR 已寫明）：`promoVideo` 的實際形狀、v4 回應的欄位名稱、`drmVersion`。遇到 `[trailer] encrypted` 時，記下請求數與 release。
- swe-197 的 worktree 已刪除（分支保留）。它的 scratchpad 沒有 build 產物。
