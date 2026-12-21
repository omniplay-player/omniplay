# 測試報告：UX-DETAIL-COLLECTION

- **Issue／PR：** issue #419，PR #420（head `90303a77`）
- **Review：** PASS（PR #420 的 review，head `90303a77`）
- **合併 commit：** `74de655f`（`tools/issue.py merge 420`）
- **版號線：** v0.7.0（`docs/releases/next.md` 的 0.7.0 目標任務）
- **日期：** 2026-12-21

## 改動檔案（合併 commit 相對 main）

```
 docs/design/UX-DETAIL-COLLECTION.md             | 191 ++++++++++++
 docs/usage.md                                   |  41 ++-
 src/browse.rs                                   |  63 +++-
 src/browse_details.rs                           | 369 +++++++++++++++++++++++-
 src/browse_similar.rs                           |  61 +++-
 src/catalog.rs                                  |  11 +
 src/theme.rs                                    |  35 +++
 tests/fixtures/browse/gen-ux-collection.py      |  81 ++++++
 tests/fixtures/browse/titles-ux-collection.json | 327 +++++++++++++++++++++
```

- 本 PR 是第 1 段（lead 決定 139 補充）。
- 第 1 段的內容：
  - 電影的「選集」區塊。
  - 右欄演員後面的「更多」。
  - 最下面的「關於《片名》」區塊。
- REQ-UX-081 (5)、(6) 與 Netflix 的選集資料在後續任務 UX-DETAIL-COLLECTION-NF。本 PR 沒有新的 Netflix 請求。
- 新假資料有 3 部片：
  - 89801：電影，13 位演員，系列 7 部，3 部類似影片。
  - 89802：電影，3 位演員，沒有系列。
  - 89803：影集，有系列資料。

## 檢查程序

1. 合併前確認 PR head 是 `90303a77`，最新 review 的 head 也是它。分支的基底是新歷史（`c895a66` 是它的祖先）。`git merge-tree` 對 main 沒有衝突。
2. 確認任務在 `docs/releases/next.md` 的 0.7.0 目標任務。
3. 確認 PR 的 Actions（`linux`、`windows`）都通過。
4. 合併前確認 `git log origin/main..main` 的作者都是 `wusung`。
5. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 420`。
6. 從 `../wt/platform-merge` 複製執行檔。它的 `src`、`tests`、`Cargo.*` 和合併 commit 相同。
7. 用新執行檔執行 `browse --fake tests/fixtures/browse` 5 次。
   - 指令加主 tree 的 `tools/headless.sh`，設 `NFVIEW_UI_LAYOUT=1` 與 `OMNIPLAY_NO_AUDIO=1`。
   - 視窗 1280×720。
   - 用暫時的 `HOME` 與 4 個 XDG 變數。
   - 搜尋完整片名，開詳細頁：`2:key=enter;4:key=slash;5:text=<片名>;7:key=enter;8:key=enter`。
   - c1：89801，截圖，再點「更多」（`10.5:tap=1000,336`），截圖。
   - c2：89802，截圖。
   - c3：89803，截圖。
   - c4：89801，按 `Tab` 2 次，再按 `Enter`。
   - c5：89801，點選集的第 2 張卡片（`10:tap=640,600`），播放中按 `Esc`。
8. 用 `tools/regress.sh` 比較新執行檔與前次結果（UX-FLICK-SNAP 合併後）。

只用假資料。直接播放用假目錄的公開測試內容。platform 沒有送服務的請求。

## 結果

第 7 步（`[ui] layout details` 行）：

| 測試 | 片 | `more` | `collection` | `similar` | `about` | `page` |
|---|---|---|---|---|---|---|
| c1 開啟 | 89801 | `985,328,30,17` | `7:3x3 card=301x308 top=436` | `3:3x1 top=1466` | `172,1882,936,64:cast=13` | `off=0 max=1258` |
| c1 點「更多」後 | 89801 | `985,-930,30,17:focus` | `7:3x3` | `3:3x1` | `172,624,936,64:cast=13` | `off=1258 max=1258` |
| c2 | 89802 | `-` | `-` | `-` | `172,467,936,64:cast=3` | `off=0 max=0` |
| c3 | 89803（影集） | `985,328,30,17` | `-` | `-` | `cast=5` | `max=198` |
| c4 `Enter` 後 | 89801 | `focus` | `7:3x3` | `3:3x1` | `172,624,936,64:cast=13` | `off=1258 max=1258` |

- c1 截圖（開啟）：
  - 右欄是 `演員：林測試, 陳範例, 王假名, 更多`（照畫面原文）。「更多」是斜體。
  - 標題左邊有圖示，標題是「《選集測試系列》選集」。
  - 第 1 列的右上角是「共 26 集」「1 小時 27 分鐘」「1 小時 9 分鐘」。
  - 選集的 `corners=kind,len,len,kind,len,kind,len`。
- c1 點「更多」：
  - log：`t=10.538 details more id=89801 top=10`。
  - `[ui] scroll details` 在 194.02 ms 到目標。
  - 點了之後 log 沒有新的 `[fake]` 請求。
- c1 截圖（點「更多」後）：
  - 「類似影片」的下面是「關於《選集測試電影》」。
  - 13 位演員照假資料的順序。
  - 區塊在 y 624～688，整個在可見範圍（92～720）內。
- c4：
  - log 依序有 `details focus=mylist`、`details focus=more`、`t=12.003 details more id=89801 top=10`。
  - 版面和 c1 點「更多」後相同。
- c5：
  - log 依序有 `[ui] loading show kind=play t=10.047`、`page=details collection play index=1 id=89812`、`play direct load id=89812 kind=movie`、`play request id=89812 title=89812 direct=true`。
  - log 沒有 `page=details open id=89812`。
  - 按 `Esc`：`play end id=89812 via=Esc license released`、`page=details back from play id=89812`、`page=details resume id=89801`。
- 區塊順序（c1 開啟時的 y）：選集 436，類似影片 1466，關於 1882。

| 驗收條件 | 指令或步驟 | 結果 |
|---|---|---|
| REQ-UX-080 (1) | c1 | 右欄是前 3 位與「更多」 |
| REQ-UX-080 (2) | c1 | 0.2 秒內捲到「關於」。區塊有 13 位演員，順序和假資料相同。沒有新的請求 |
| REQ-UX-080 (3) | c2 | 沒有「更多」，「關於」有 3 位演員 |
| REQ-UX-080 (4) | c4 | 結果和 (2) 相同 |
| REQ-UX-081 (1) | c1 | 7 張卡片排成 3、3、1，右上角文字和假資料相同 |
| REQ-UX-081 (2) | c1 | 順序是選集、類似影片、關於。這也驗證了 UX-DETAIL-SIMILAR 留下的 REQ-UX-012 (b) |
| REQ-UX-081 (3) | c2、c3 | 沒有系列資料的電影與影集都沒有選集區塊，也沒有空的標題 |
| REQ-UX-081 (4) | c5 | 點卡片直接播放那部片，`Esc` 回到原本的詳細頁 |
| REQ-UX-081 (5)、(6) | — | 在 UX-DETAIL-COLLECTION-NF |
| 2. Netflix 的請求 | review | 本 PR 沒有新的 Netflix 請求（PR 內文、review PASS） |
| 3. 單元測試 | merge log | `browse_details::tests` 的 `collection_cards`、`cast_three_and_more`、`more_scrolls_to_about`、`tab_to_more_and_enter`、`collection_card_plays_and_back` 都 ok |
| 3. build、test、clippy | `tools/issue.py merge 420`（platform-merge） | 都通過。lib passed 988，failed 0，ignored 4，其他 24 passed，合計 1012（前次 1007）。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-420.log` |
| 3. PR 的 Actions | `gh pr checks 420` | `linux` pass（3m35s），`windows` pass（1m28s） |
| 3. regress | 第 8 步 | `summary pass=16 diff=0`，`load_max` 是 22.63，`lowload=1`。見「其他」的第 1 次結果 |
| 合併與 push | 同條件 3 | `MERGED PR #420 (UX-DETAIL-COLLECTION) as 74de655f; pushed main`。作者都是 `wusung` |
| 執行檔大小 | `stat` | 前次 31744840 bytes，改後 31756552 bytes |

## 其他

- 第 1 次 regress 和第 7 步同時執行，結果是 `pass=15 diff=1`。
  - 差異只有 `play.dropped_pct`：base 0.00，這次 0.70（規則 `<=base+0.5,<1`）。
  - 那次的 `load_end` 是 41.79，`load_max` 是 52.33。
  - 第 7 步結束後重跑，結果是 `pass=16 diff=0`，`play.dropped_pct=0.00`。上表用重跑的結果。
- 點「更多」後，「關於」停在頁面底（y 624），不在可見範圍的頂端。這是 review M1 修正後的做法，照 lead 在 issue #419 的解讀：捲到頂端，夾限在頁面底。設計文件 2.1 節已寫明。
- c5 的 log 有 1 行 `[ui] bar title: <片名>`。這行是播放畫面原有的 log（`src/ui.rs`），不是本任務新增的。
