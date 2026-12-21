# 測試報告：UX-TRAILER-LIST

- **Issue／PR：** issue #423，PR #425（head `a87c0c51`）
- **Review：** PASS（PR #425 的 review，head `a87c0c51`）
- **合併 commit：** `4056bf07`（`tools/issue.py merge 425`）
- **版號線：** v0.7.0（`docs/releases/next.md` 的 0.7.0 目標任務）
- **日期：** 2026-12-21

## 改動檔案（合併 commit 相對 main）

```
 docs/catalog/api.md                          |  43 +++++
 docs/design/UX-TRAILER-LIST.md               | 154 ++++++++++++++++
 docs/usage.md                                |  16 +-
 src/browse.rs                                |  82 ++++++---
 src/browse_details.rs                        | 158 ++++++++++++++---
 src/catalog.rs                               | 253 ++++++++++++++++++++++++++-
 src/theme.rs                                 |  12 +-
 src/trailer.rs                               | 154 ++++++++++++++--
 tests/fixtures/browse/titles-ux-trailer.json |   4 +
```

- 「預告及更多資訊」區塊列出多個預告，最多 3 欄（lead 決定 141 與補充）。
- 清單的來源：
  - `promoVideo`。
  - `DetailModal` 的 `supplementalVideosList`。
- `supplementalVideosList` 有 id 時，在 `DetailModal` 之後送 1 次 `DetailModalTrailers`，取得項目的標題與長度。
- `opaqueImageFormat` 送 `"JPG"`（決定 140 補充）。
- 新假資料 89405：影集，4 個預告。

## 檢查程序

1. 合併前確認 PR head 是 `a87c0c51`，最新 review 的 head 也是它。分支的基底是新歷史（`c895a66` 是它的祖先），也含 #424（`097e4957`）。`git merge-tree` 對 main 沒有衝突。
2. 確認任務在 `docs/releases/next.md` 的 0.7.0 目標任務。
3. 確認 PR 的 Actions（`linux`、`windows`）都通過。
4. 合併前確認 `git log origin/main..main` 的作者都是 `wusung`。
5. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 425`。沒有用 `--force`。
6. 從 `../wt/platform-merge` 複製執行檔。它的 `src`、`tests`、`Cargo.*` 和合併 commit 相同。
7. 用新執行檔執行 `browse --fake tests/fixtures/browse`。
   - 指令加主 tree 的 `tools/headless.sh`，設 `NFVIEW_UI_LAYOUT=1` 與 `OMNIPLAY_NO_AUDIO=1`。
   - 視窗 1280×720。
   - 用暫時的 `HOME` 與 4 個 XDG 變數。
   - 搜尋完整片名，開詳細頁：`2:key=enter;4:key=slash;5:text=<片名>;7:key=enter;8:key=enter`。
   - L2：89405，滾輪往下 10 格，點第 3 個項目（`12:tap=817,424`），第 20 秒按 `Esc`。
   - L3、L4：89405，按 `Tab` 2 次、`→` 2 次、`Enter`，播到結尾。L4 在第 63、70、80 秒截圖。
   - L5、L6：89405，在播放鍵按 `Enter` 播主片，第 17 秒按 `Esc`。L6 再捲到預告區塊截圖。
8. 用新、舊 2 個執行檔各開 3 部片，比較 layout 行與截圖。
   - 舊執行檔：前次合併（UX-DETAIL-COLLECTION-NF）。
   - 片：89401（1 個預告）、89403（沒有預告）、89404（影集，1 個預告）。
9. 用 `tools/regress.sh` 比較新執行檔與前次結果（UX-DETAIL-COLLECTION-NF 合併後）。

只用假資料與公開測試內容。platform 沒有送服務的請求。

## 結果

第 7 步：

- 開啟時：`layout trailer id=89405 section=yes item=172,849,242,165 focus=other items=4 at=0`。
- L2（點第 3 個）：
  - log 依序有 `trailer start`、`play request trailer title=89405 index=2`、`[fake] trailer id=90089453 content=clear`、`[trailer] clear`、`[video] path=libav scheme=clear`。
  - `Esc`：`trailer end reason=back`、`back from trailer id=89405 focus=trailer`。
  - 回來後：`item=696,342,242,165 focus=trailer items=4 at=2`（第 3 欄）。
- L3（鍵盤）：
  - `details focus=trailer index=2` 之後按 `Enter`，播的也是 `index=2`。
  - 播完：`trailer end reason=eof`、`back from trailer id=89405 focus=trailer`。
  - L4 第 80 秒的截圖：
    - 4 個項目排成 3、1。
    - 標題依序是「預告片」「第 1 季預告」「幕後花絮：拍攝現場的一天，這…」，第 4 個在第 2 列。
    - 焦點框在第 3 個。
- L5、L6（主片）：
  - `play request id=89405101`，`Esc` 後 `back from play id=89405`。
  - 回來後 `layout trailer … items=4 at=0`，清單還在。
- 每次開詳細頁 `[fake] detailmodal` 都只有 1 次。播完預告或主片回來後沒有再送。

第 8 步：

| 片 | layout 行（最後 2 行） | 截圖 |
|---|---|---|
| 89401 | 相同（`section=yes item=172,476,242,165`，沒有 `items=`） | 逐位元相同 |
| 89403 | 相同（`section=no item=-`） | 逐位元相同 |
| 89404 | 相同（`section=yes item=172,949,242,165`） | 逐位元相同 |

| 驗收條件 | 指令或步驟 | 結果 |
|---|---|---|
| 1. 4 個預告 | 第 7 步 L2～L4，單元測試 `list_of_four`、`trailer_grid` | 4 個項目，順序和資料相同。點第 3 個播 `index=2`，回來焦點在第 3 個 |
| 2. 1 個預告、沒有預告 | 第 8 步，單元測試 `one_and_none` | layout 與截圖和前次相同 |
| 3. 請求種類 | 第 7 步，單元測試 `detail_more_trailers`、`detail_modal_supplementals`、`trailers_answers` | 假資料：`DetailModal` 每頁 1 次，回來不重送。Netflix 的請求見「其他」 |
| 4. build、test、clippy | `tools/issue.py merge 425`（platform-merge） | 都通過。lib passed 1006，failed 0，ignored 4，其他 24 passed，合計 1030（前次 1024）。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-425.log` |
| 4. PR 的 Actions | `gh pr checks 425` | `linux` pass（3m32s），`windows` pass（1m25s） |
| 4. regress | 第 9 步 | `summary pass=16 diff=0`，`load_max` 是 11.08，`lowload=1` |
| 合併與 push | 同條件 4 | `MERGED PR #425 (UX-TRAILER-LIST) as 4056bf07; pushed main`。作者都是 `wusung` |
| 執行檔大小 | `stat` | 前次 31801792 bytes，改後 31826016 bytes |

## 其他

- 驗收條件 3 寫「沒有 `DetailModalTrailers`」。lead 決定 141 補充改成：有 `supplementalVideosList` 時送 1 次 `DetailModalTrailers`。單元測試 `detail_more_trailers` 檢查請求順序：
  - 有 node 時：`DetailModal`，再 `DetailModalTrailers`。
  - 沒有 node 時：只有 `DetailModal`。
  - review 照決定 141 補充判定 PASS。
- **已有的問題（不是本任務造成）：** 預告播到結尾後，要約 13 秒才回到詳細頁。
  - L4 的 log：
    - `t=60.894` 有 `trailer ended pos=59.960; back to the details page` 與 `back via=ended`。
    - `t=74.147` 才有 `play end id=trailer via=ended` 與 `trailer end reason=eof`。
  - L4 的截圖：
    - 第 63、70 秒仍是預告的畫面，2 張的畫格不同。
    - 第 80 秒是詳細頁。
  - UX-TRAILER-BTN 的 t1（89401）也一樣：`t=60.705` 到 `t=74.408`。
  - REQ-UX-072 (3) 要求 2 秒內回到詳細頁。交 lead 判斷。
- qa 用 Netflix 實測時，請確認 `[catalog] trailers` 行的鍵名與項目數。
