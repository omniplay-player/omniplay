# 測試報告：UX-DETAIL-COLLECTION-NF

- **Issue／PR：** issue #422，PR #424（head `f14fe8a6`）
- **Review：** PASS（PR #424 的 review，head `f14fe8a6`）
- **合併 commit：** `097e4957`（`tools/issue.py merge 424`）
- **版號線：** v0.7.0（`docs/releases/next.md` 的 0.7.0 目標任務）
- **日期：** 2026-12-21

## 改動檔案（合併 commit 相對 main）

```
 docs/catalog/api.md                 |  36 +++++
 docs/design/UX-DETAIL-COLLECTION.md |  35 ++++-
 docs/usage.md                       |  26 +++-
 src/browse.rs                       |  30 +++-
 src/browse_details.rs               |  98 +++++++++++--
 src/browse_similar.rs               |  26 +++-
 src/catalog.rs                      | 265 +++++++++++++++++++++++++++++++++---
```

- UX-DETAIL-COLLECTION 的第 2 段（REQ-UX-081 (5)、(6)，lead 決定 139）。
- 選集的資料來源：
  - 系列從 `DetailModal` 回應的 `titleGroupMemberships[0]` 讀。
  - 卡片用 `PreviewModalVideoTitleGroup` 取得。
- 只有電影，而且系列資料完整時才送。影集與沒有系列的電影不送。
- 區塊標題直接用系列名，不再加「《》選集」。
- 假目錄新增 `--fake-fail titlegroup:<from>:<to>`，只讓選集請求失敗。

## 檢查程序

1. 合併前確認 PR head 是 `f14fe8a6`，最新 review 的 head 也是它。分支的基底是新歷史（`c895a66` 是它的祖先）。`git merge-tree` 對 main 沒有衝突。
2. 確認任務在 `docs/releases/next.md` 的 0.7.0 目標任務。
3. 確認 PR 的 Actions（`linux`、`windows`）都通過。
4. 合併前確認 `git log origin/main..main` 的作者都是 `wusung`。
5. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 424`。
6. 從 `../wt/platform-merge` 複製執行檔。它的 `src`、`tests`、`Cargo.*` 和合併 commit 相同。
7. 用新執行檔執行 `browse --fake tests/fixtures/browse` 5 次。
   - 指令加主 tree 的 `tools/headless.sh`，設 `NFVIEW_UI_LAYOUT=1` 與 `OMNIPLAY_NO_AUDIO=1`。
   - 視窗 1280×720。
   - 用暫時的 `HOME` 與 4 個 XDG 變數。
   - 搜尋完整片名，開詳細頁：`2:key=enter;4:key=slash;5:text=<片名>;7:key=enter;8:key=enter`。
   - k1：89801（有系列的電影），截圖。
   - k2：89801，加 `--fake-fail titlegroup:0:60`，截圖。
   - k3：89802（沒有系列的電影）。
   - k4：89803（影集，有系列資料）。
   - k5：89801，點選集的第 2 張卡片（`10:tap=640,600`），第 16 秒按 `Esc`。
8. 數每次的 `[fake] detailmodal`、`[fake] similars`、`[fake] titlegroup` 行，確認每頁的請求數。
9. 用 `tools/regress.sh` 比較新執行檔與前次結果（DEF-TRAILER-NOID 合併後）。

只用假資料。直接播放用假目錄的公開測試內容。platform 沒有送服務的請求。

## 結果

第 7、8 步：

| 測試 | DetailModal | similars | titlegroup | `collection=` | `similar=` | 其他 |
|---|---|---|---|---|---|---|
| k1 | 1 | 1（`n=3`） | 1（`n=7`） | `7:3x3 top=436 corners=kind,len,len,kind,len,kind,len` | `3:3x1 top=1466` | `collection ready count=7` |
| k2 | 1 | 1（`n=3`） | 失敗 | `-` | `3:3x1 top=436` | 1 行 `error page=details collection (catalog: network error (3 retries failed))` |
| k3 | 1 | 不送 | 不送 | `-` | `-` | — |
| k4 | 1 | 不送 | 不送 | `-` | `-` | 影集 |
| k5 | 1 | 1 | 1 | 回來後 `7:3x3 top=436` | 回來後 `3:3x1 top=1466` | 見下方 |

- k1 截圖：標題是「選集測試系列」，左邊有圖示。第 1 列的右上角是「共 26 集」「1 小時 27 分鐘」「1 小時 9 分鐘」。
- k2：
  - 詳細頁照常開啟。
  - 選集區塊沒有了，「類似影片」移到原本選集的位置（`top=436`），沒有空位。
- k5：
  - log 依序有 `collection play index=1 id=89812`、`back from play id=89812`、`resume id=89801`。
  - 回到詳細頁後，3 種請求的次數仍是各 1 次，選集區塊還在。
- k1～k5 的 log 沒有片名（不算播放畫面原有的 `[ui] bar title` 行）。

| 驗收條件 | 指令或步驟 | 結果 |
|---|---|---|
| 1. REQ-UX-081 (5) | 第 7 步 k2，單元測試 `collection_failure_no_section`、`title_group_failure` | 詳細頁照常，沒有選集區塊，log 1 行，沒有片名。測試 ok |
| 2. REQ-UX-081 (6) | 第 8 步，單元測試 `detail_more_title_group`、`collection_one_request` | 有系列的電影：DetailModal 1 次、similars 1 次、titlegroup 1 次。影集與沒有系列的電影不送 titlegroup。測試 ok |
| 3. 單元測試 | merge log | `detail_more_title_group`（id、version、5 個 variables、`ids` 順序、7 張卡片）、`detail_modal_title_group`（空、`kind` 不是 `TITLE`、影集）、`collection_kept_after_play` 都 ok |
| 3. 播完回來 | 第 7 步 k5 | 沒有重送，區塊還在 |
| 4. build、test、clippy | `tools/issue.py merge 424`（platform-merge） | 都通過。lib passed 1000，failed 0，ignored 4，其他 24 passed，合計 1024（前次 1018）。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-424.log` |
| 4. PR 的 Actions | `gh pr checks 424` | `linux` pass（3m30s），`windows` pass（1m26s） |
| 4. regress | 第 9 步 | `summary pass=16 diff=0`，`load_max` 是 10.30，`lowload=1`。見「其他」的第 1 次結果 |
| 合併與 push | 同條件 4 | `MERGED PR #424 (UX-DETAIL-COLLECTION-NF) as 097e4957; pushed main`。作者都是 `wusung` |
| 執行檔大小 | `stat` | 前次 31768280 bytes，改後 31801792 bytes |

## 其他

- 第 1 次 regress 的結果是 `pass=15 diff=1`。
  - 差異只有 `play.dropped_pct`：base 0.00，這次 0.69（規則 `<=base+0.5,<1`）。
  - 那次的 `load_max` 是 36.55。
  - 用 `tools/lowload.sh --max 12 --hold 10` 等負載降低後重跑，結果是 `pass=16 diff=0`，`play.dropped_pct=0.00`。
- PR 寫的不確定事項：`PreviewModalVideoTitleGroup` 的 `variables` 沒有 `opaqueImageFormat`。`boxart` 是 WEBP 時，卡片沒有圖片。qa 用 Netflix 實測時要看卡片有沒有圖片。
