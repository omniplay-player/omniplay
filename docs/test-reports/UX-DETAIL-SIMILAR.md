# 測試報告：UX-DETAIL-SIMILAR

- **Issue／PR：** issue #414，PR #415（head `ce39c3fa`）
- **Review：** PASS（PR #415 的 review，head `ce39c3fa`）
- **合併 commit：** `e245a683`（`tools/issue.py merge 415`）
- **版號線：** v0.7.0（`docs/releases/next.md` 的 0.7.0 目標任務）
- **日期：** 2026-12-21

## 改動檔案（合併 commit 相對 main）

```
 docs/design/UX-DETAIL-SIMILAR.md             | 159 +++++++++
 docs/usage.md                                |  56 +++-
 src/bin/omniplay/commands/browse.rs          |  15 +
 src/browse.rs                                |  99 +++++-
 src/browse_details.rs                        |  31 +-
 src/browse_similar.rs                        | 463 +++++++++++++++++++++++++++
 src/catalog.rs                               | 259 ++++++++++++++-
 src/lib.rs                                   |   1 +
 src/netdelay.rs                              |  26 ++
 src/service.rs                               |  12 +
 src/theme.rs                                 |  42 +++
 tests/fixtures/browse/gen-ux-similar.py      |  82 +++++
 tests/fixtures/browse/titles-ux-similar.json | 282 ++++++++++++++++
```

- 詳細頁加「類似影片」區塊。卡片排成 3 欄。
- 區塊在整頁捲動的範圍內（UX-DETAIL-EPROWS）。
- Netflix 的資料來自 `VideoDetailsModalSimilars`，每次開詳細頁送 1 次。直接播放不送。
- 新假資料有 4 部片：
  - 89701：電影，7 部類似影片。
  - 89702：影集，3 部類似影片。
  - 89703：沒有類似影片。
  - 89711：影集，2 部類似影片。

## 檢查程序

1. 合併前確認 PR head 是 `ce39c3fa`，最新 review 的 head 也是它。分支的基底是新歷史（`c895a66` 是它的祖先）。`git merge-tree` 對 main 沒有衝突。
2. 確認任務在 `docs/releases/next.md` 的 0.7.0 目標任務。
3. 確認 PR 的 Actions（`linux`、`windows`）都通過。
4. 合併前確認 `git log origin/main..main` 的作者都是 `wusung`。
5. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 415`。
6. 從 `../wt/platform-merge` 複製執行檔。它的 `src`、`tests`、`Cargo.*` 和合併 commit 相同。
7. 用新執行檔執行 `browse --fake tests/fixtures/browse` 7 次。
   - 指令加主 tree 的 `tools/headless.sh`，設 `NFVIEW_UI_LAYOUT=1` 與 `OMNIPLAY_NO_AUDIO=1`。
   - 視窗 1920×1080（`OMNIPLAY_WINDOW_SIZE`）。
   - 用暫時的 `HOME` 與 4 個 XDG 變數。
   - 搜尋完整片名，開詳細頁：`2:key=enter;4:key=slash;5:text=<片名>;7:key=enter;8:key=enter`。
   - s1：89701，截圖。
   - s2：89701，點第 2 列中間的卡片，再按 `Esc`。
   - s3：89701，滾輪往下 15 格，截圖。
   - s4：89702，截圖。
   - s5：89703，截圖。
   - s6：89701，加 `--fake-fail similars:0:60`。
   - s7：89702，滾輪往下 15 格，點第 1 張卡片，再按 `Esc`。
8. 用 `tools/regress.sh` 比較新執行檔與前次結果（UX-DETAIL-EPROWS 合併後）。

只用假資料。platform 沒有送服務的請求。

## 結果

第 7 步（`[ui] layout details` 行的 `similar=` 與 `page`）：

| 測試 | 片 | `similar=` | 整頁捲動 |
|---|---|---|---|
| s1 | 89701 | `7:3x3 card=301x308 top=436 corners=kind,len,kind,len,kind,len,kind` | `off=0 max=418 content=1406 view=988` |
| s3 | 89701 | 同 s1，`top` 從 102 到 18 | `off` 從 334 到 418 |
| s4 | 89702 | `3:3x1 card=301x308 top=926 corners=kind,len,len` | `off=0 max=262 content=1250` |
| s5 | 89703 | `-` | `max=0 content=375` |
| s6 | 89701 | `-` | `max=0 content=376` |
| s7 | 89711 | `2:2x1 card=301x308 top=791 corners=len,kind` | `off=0 max=126 content=1114` |

- 類似影片讀完前，區塊不畫，log 是 `similar=-`。讀完後才加區塊。s1 是 `similars ready count=7 ms=503`。
- s1 截圖：
  - 標題是「類似影片」，3 欄。
  - 第 1、2 列的右上角依序是「迷你影集」「2 小時 7 分鐘」「共 16 集」「45 分鐘」「2 季」「1 小時 30 分鐘」。
  - 每張卡片有分級、年份與簡介。高畫質的框只在假資料有高畫質的卡片。
  - 沒有「+」。
- s3 截圖：捲到底，第 3 列有 1 張卡片，右上角是「限定影集」。
- s2：
  - 點卡片：`t=11.052 page=details similar open index=4 id=89715`。
  - 詳細頁：`t=11.552 page=details ready ms=500 id=89715`。
  - 89715 沒有類似影片（`n=0`），版面行是 `similar=-`。
  - `Esc`：`page=details resume id=89701`、`page=details back`。版面行和開啟前相同（`similar=7:3x3 … top=436`，`off=0 max=418`）。
- s7：
  - 點卡片：`t=13.042 page=details similar open index=0 id=89711`。
  - 詳細頁：`t=13.543 page=details ready ms=500 id=89711`，有 2 張卡片。
  - `Esc`：回到 89702，`off=262 max=262`，和點之前的捲動位置相同。
- s6：
  - log 有 `[fake] similars failed (injected)` 與 1 行 `error page=details similars (catalog: network error (3 retries failed))`。
  - 詳細頁照常開啟（`page=details ready ms=501 id=89701`）。
  - `content=376`，和沒有類似影片的 89703（375）只差 1，沒有空的標題與空位。
- s1～s7 的 log 都沒有片名（`rg -c 類似` 是 0）。

| 驗收條件 | 指令或步驟 | 結果 |
|---|---|---|
| REQ-UX-012 (a) | 第 7 步 s1、s3、s4 | 7 張卡片排成 3、3、1。右上角、分級、年份、簡介和假資料相同。沒有「+」 |
| REQ-UX-012 (b) | — | 假資料沒有系列資料的電影。區塊順序留給 UX-DETAIL-COLLECTION |
| REQ-UX-012 (c) | 第 7 步 s6 | 沒有區塊與標題，log 有 1 行失敗，沒有片名 |
| REQ-UX-012 (d) 點卡片 | 第 7 步 s2、s7 | 點卡片後 2 秒內（500 ms）換成那部片的詳細頁。`Esc` 回到上一個詳細頁 |
| REQ-UX-012 (d) 請求 | review | review PASS 已確認 |
| 1. 單元測試 | merge log | `catalog::tests::similars_request_and_cards`、`similars_errors_and_empty`、`similars_404_refreshes_site_once`、`netdelay::tests::similars_passes_through`、`service::tests::default_similars_empty` 都 ok |
| 1. 單元測試（畫面） | merge log | `browse_similar::tests` 的 9 個測試都 ok（`injected_passes_similars_on`、`seven_cards_one_request`、`none_and_show`、`failure_no_section`、`open_card_and_back`、`back_resends_what_was_loading`、`direct_play_no_request`、`heights`、`corner_and_facts`） |
| 2. log 沒有片名 | 第 7 步，單元測試 | s1～s7 沒有片名 |
| 3. 只多 1 個請求 | review，單元測試 `seven_cards_one_request`、`direct_play_no_request` | ok |
| 4. 既有行為不變 | 單元測試，第 8 步 | 都通過 |
| 5. build、test、clippy | `tools/issue.py merge 415`（platform-merge） | 都通過。passed 1005，failed 0，ignored 4（前次 991）。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-415.log` |
| 5. PR 的 Actions | `gh pr checks 415` | `linux` pass（3m6s），`windows` pass（1m54s） |
| 5. regress | 第 8 步 | `summary pass=16 diff=0`，`load_max` 是 52.16，`lowload=1` |
| 合併與 push | 同條件 5 | `MERGED PR #415 (UX-DETAIL-SIMILAR) as e245a683; pushed main`。作者都是 `wusung` |
| 執行檔大小 | `stat` | 前次 31627216 bytes，改後 31748096 bytes |

## 其他

- s3 截圖：捲動後，右上角的「關閉 Esc」按鈕停在原位。它蓋住第 1 列第 3 張卡片的右上角文字。網頁版的關閉按鈕會不會跟著捲動，platform 沒有確認。交 lead 判斷。
- qa 實測時用 Netflix 確認 `VideoDetailsModalSimilars` 的卡片數和網頁版相同。
