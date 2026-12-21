# 測試報告：DEF-TRAILER-NOID 與 DEF-SIMILAR-IDS

- **Issue／PR：** issue #387，PR #421（分支 `UX-TRAILER-BTN-NOID`，head `d0a8e0e8`）
- **Review：** PASS（PR #421 的 review，head `d0a8e0e8`）
- **合併 commit：** `ae538486`（`tools/issue.py merge 421`）
- **版號線：** v0.7.0（`docs/releases/next.md` 的 0.7.0 目標任務）
- **日期：** 2026-12-21

本 PR 修 2 個缺陷。本報告同時記錄 2 個任務。

## 改動檔案（合併 commit 相對 main）

```
 docs/catalog/api.md                 |   6 +-
 docs/usage.md                       |  28 ++-
 src/bin/omniplay/commands/browse.rs |  16 +-
 src/browse.rs                       |  76 +++++---
 src/browse_details.rs               |   2 +-
 src/browse_similar.rs               |  49 ++++-
 src/catalog.rs                      | 365 +++++++++++++++++++++++++++++-------
 src/netdelay.rs                     |  24 ++-
 src/service.rs                      |  18 +-
 src/trailer.rs                      |  93 ++++++++-
```

- DEF-TRAILER-NOID（lead 決定 138）：
  - 預告 id 改從 GraphQL `DetailModal` 取（`unifiedEntities[0].promoVideo.id`）。
  - Falcor 的 `promoVideo` 欄位與舊的解析已刪除。
- DEF-SIMILAR-IDS（lead 決定 140）：
  - `VideoDetailsModalSimilars` 的 `ids` 改用 `DetailModal` 回應的 `similars[].videoId`。
  - `enableEntityCapabilityStates` 改成 `false`。
  - `opaqueImageFormat` 維持 `"JPG"`（lead 選 B）。
  - 電影長度的鍵改成 `displayRuntimeSec`。
- 每個詳細頁 1 個背景工作，依序送 `DetailModal`，再送 similars。直接播放不送。
- manifest、license 與播放路徑沒有改。

## 檢查程序

1. 合併前確認 PR head 是 `d0a8e0e8`，最新 review 的 head 也是它。分支的基底是新歷史（`c895a66` 是它的祖先），也含 #420（`74de655f`）。`git merge-tree` 對 main 沒有衝突。
2. 確認 UX-TRAILER-BTN、DEF-TRAILER-NOID、DEF-SIMILAR-IDS 都在 `docs/releases/next.md` 的 0.7.0 目標任務。
3. 確認 PR 的 Actions（`linux`、`windows`）都通過。
4. 合併前確認 `git log origin/main..main` 的作者都是 `wusung`。
5. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 421`。
6. 從 `../wt/platform-merge` 複製執行檔。它的 `src`、`tests`、`Cargo.*` 和合併 commit 相同。
7. 用新執行檔執行 `browse --fake tests/fixtures/browse` 6 次。
   - 指令加主 tree 的 `tools/headless.sh`，設 `NFVIEW_UI_LAYOUT=1` 與 `OMNIPLAY_NO_AUDIO=1`。
   - 用暫時的 `HOME` 與 4 個 XDG 變數。
   - 搜尋完整片名，開詳細頁：`2:key=enter;4:key=slash;5:text=<片名>;7:key=enter;8:key=enter`。
   - n1：89401（預告不加密），1280×720。點預告項目（`11:tap=293,558`），第 20 秒按 `Esc`。
   - n2：89402（預告有加密，Sintel），1280×720。點預告項目，第 22 秒按 `Esc`。
   - n3：89403（沒有預告），1280×720。
   - n4：89701（7 部類似影片），1920×1080。
   - n5：89701，1920×1080，加 `--fake-fail similars:0:60`。
   - n6：89702（3 部類似影片），1920×1080。
8. 數每次的 `[fake] detailmodal` 與 `[fake] similars` 行，確認每頁的請求數。
9. 用 `tools/regress.sh` 比較新執行檔與前次結果（UX-DETAIL-COLLECTION 合併後）。

只用假資料。platform 沒有送服務的請求。

## 結果

第 7、8 步：

| 測試 | DetailModal | similars | 預告 | 類似影片 | 其他 |
|---|---|---|---|---|---|
| n1 | 1 次 | 不送（`no similars`） | `detail trailer=yes`，`item=172,476,242,165` | `-` | 見下方 |
| n2 | 1 次 | 不送 | `detail trailer=yes` | `-` | 見下方 |
| n3 | 1 次 | 不送 | `detail trailer=no` | `-` | — |
| n4 | 1 次 | 1 次，`n=7` | `detail trailer=no` | `7:3x3 top=436` | `similars ready count=7` |
| n5 | 失敗 | 不送 | `detail trailer=no` | `-` | 1 行 `error page=details detailmodal (catalog: network error (3 retries failed))` |
| n6 | 1 次 | 1 次，`n=3` | `detail trailer=no` | `3:3x1 top=926` | `similars ready count=3` |

- n1（不加密）：
  - log 依序有 `trailer start`、`[trailer] clear`、`[video] path=libav scheme=clear`。
  - `Esc`：`play end id=trailer via=Esc no license`、`trailer end reason=back`、`back from trailer id=89401 focus=trailer`。
  - 回到詳細頁後沒有再送 `DetailModal`。
- n2（有加密）：
  - log 依序有 `trailer start`、`[trailer] encrypted`、`license request id=trailer`、`[video] path=cdm scheme=cenc`。
  - `Esc`：`play end id=trailer via=Esc license released`，再 `trailer end reason=back`，`focus=trailer`。
- n5：`--fake-fail` 的 `similars` op 在假目錄套用到整個背景工作，所以 `DetailModal` 失敗。詳細頁照常開啟，沒有預告與類似影片區塊。
- 詳細頁的 log 沒有片名。n1、n2 各有 1 行 `[ui] bar title: <片名>`，這是播放畫面原有的 log（`src/ui.rs`）。

| 驗收條件 | 指令或步驟 | 結果 |
|---|---|---|
| DetailModal 的請求 | merge log | `catalog::tests::detail_modal_request` ok（operationName、id、version、17 個 variables） |
| DetailModal 的解析 | merge log | `catalog::tests::detail_modal_answers` ok（有、沒有、型別不對） |
| 失敗時沒有區塊 | merge log，第 7 步 n5 | `trailer::tests::detail_modal_failure_no_section`、`browse_similar::tests::failure_no_section` ok。n5 沒有區塊，log 有 1 行 |
| 請求次數 | merge log，第 8 步 | `catalog::tests::detail_more_requests` ok。n1～n6 每頁 `DetailModal` 最多 1 次，similars 最多 1 次 |
| similars 的 `ids` 與 `variables` | merge log | `detail_more_requests`（25 個 ids，順序相同，空的不送）、`similars_request_and_cards`（`false`、`"JPG"`、`displayRuntimeSec`）ok |
| `displayRuntimeSec` | merge log | `catalog::tests::title_facts_graphql_entity` ok |
| 假資料的預告照舊 | 第 7 步 n1～n3 | 和 UX-TRAILER-BTN 報告的 t1～t4 相同 |
| build、test、clippy | `tools/issue.py merge 421`（platform-merge） | 都通過。lib passed 994，failed 0，ignored 4，其他 24 passed，合計 1018（前次 1012）。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-421.log` |
| PR 的 Actions | `gh pr checks 421` | `linux` pass（3m24s），`windows` pass（1m54s） |
| regress | 第 9 步 | `summary pass=16 diff=0`，`load_max` 是 16.88，`lowload=1` |
| 合併與 push | 同上 | `MERGED PR #421 (UX-TRAILER-BTN-NOID) as ae538486; pushed main`。作者都是 `wusung` |
| 執行檔大小 | `stat` | 前次 31756552 bytes，改後 31768280 bytes |

## 其他

- PR 內文寫 `player_bar::tests::progress_bar_left_button_only` 在 swe 的機器上失敗。platform-merge 的執行結果是 ok。
- 要由 qa 用 Netflix 實測的項目：
  - UX-TRAILER-BTN 驗收 (8)。
  - review N1：加密預告的 licensed manifest 次數、license 次數與釋放。
  - UX-DETAIL-SIMILAR 的卡片數和網頁版相同。
- 診斷行 `[catalog] detailmodal keys=… promo=…` 只在 Netflix 路徑印。假目錄不印。
