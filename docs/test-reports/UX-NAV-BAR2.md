# 測試報告：UX-NAV-BAR2

- **Issue／PR：** issue #270，PR #271（head `9d0c0b4`）
- **Review：** 第 3 次審查 PASS（issue #270 lead 留言）
- **合併 commit：** `6fa9b4c`（`tools/issue.py merge 271`）
- **版號線：** v0.5.0
- **日期：** 2026-12-17

## 改動檔案（合併 commit 相對 main）

```
 docs/usage.md                             |  27 +-
 src/browse.rs                             |  84 +++++-
 src/browse_home.rs                        | 430 +++++++++++++++++++++++++++---
 src/browse_nav.rs                         |  94 ++++++-
 src/disney_catalog.rs                     |   4 +-
 src/service.rs                            |   5 +-
 tests/fixtures/browse/disney-page-my.json |  13 +
 tests/fixtures/browse/gen-pages.py        |   8 +-
```

## 檢查程序

1. 合併前確認 PR head 是 `9d0c0b4`。`git merge-tree` 對 main 沒有衝突。
2. 合併經 `tools/lowload.sh --max 99 --hold 1` 取得 `nfperf.lock` 後執行（等待 1 s），再執行 `tools/issue.py merge 271`。
3. 從 `../wt/platform-merge` 複製執行檔。它的 `src` 和合併 commit 相同。
4. 用主 tree 的 `tools/headless.sh` 執行 `browse --fake tests/fixtures/browse`。暫時的 `HOME` 與 `XDG_*`，`OMNIPLAY_NO_AUDIO=1`。腳本第 1 個按鍵選設定檔，用 `size=` 改視窗寬度。
5. 用 `tools/regress.sh` 比較新執行檔與前次結果（DEF-SUB-MENU-CLOSE-POS 合併後）。

## 結果

| 項目 | 腳本的步驟 | 結果 |
|---|---|---|
| build、test、clippy | `tools/issue.py merge 271`（platform-merge） | 都通過。lib 707 passed，4 ignored，0 failed（前次 699）。`omniplay` 執行檔 23 passed。log `docs/test-reports/.merge-PR-271.log` |
| 合併與 push | 同上 | `MERGED PR #271 (UX-NAV-BAR2) as 6fa9b4c; pushed main` |
| 頂端列 8 項（寬 1280） | 截圖 | 首頁、節目、電影、最新熱門、我的清單、按照語言瀏覽、搜尋 /、設定檔 P。沒有「我的頁面」。log `bar room=1248 shown=home,shows,movies,new,my,languages,search,profile menu=` |
| 「我的清單」開頁面 | `tap=408,26` | `nav=my via=click`。Disney+ 16 ms、Netflix 500 ms ready，2 個服務各 1 個分區 |
| 頁面上按 `Esc` | `key=escape` | `page=my esc stay`、`page=languages esc stay`，留在原頁 |
| 寬 700 | `size=700,720` | `bar room=668 shown=home,shows,movies,new,browse,search,profile menu=my,languages`。截圖沒有重疊或被切掉 |
| 「瀏覽」選單 | `tap=404,26`，`key=down`，`key=enter` | `menu=browse open items=my,languages`，`focus menu=languages`，`nav=languages via=menu-enter`，500 ms ready |
| 選單開著時按 `Esc` | `tap=404,26`，`key=escape` | `menu=browse close via=esc`，只關選單 |
| 最小寬度 | `size=400,720` | 程式拒絕 400：`size width 400 below the least width, 496`。用 496 時 `bar room=464 shown=home,shows,browse,search,profile menu=movies,new,my,languages`，截圖沒有重疊 |
| log | 2 次執行 | 結束碼都是 0。`panic`、`error`、`warn` 0 行（不算 `decode_errors=0`） |
| regress | `tools/regress.sh --bin <新> --base <前次>` | `summary pass=16 diff=0`。`load_max` 是 18.57 |
| 執行檔大小 | `ls -l` | 前次 30734120 bytes，改後 30721152 bytes，少 12968 bytes |

- PR #271 第 1 輪內文寫寬 400 時 `room=368`。合併的版本設了視窗最小寬度（`with_min_inner_size`），腳本的 `size=` 小於 496 時改用 496。

## 沒有驗證的項目

- 真實服務的「我的清單」頁：由 qa 用真實帳號實測。
- 實際拖拉視窗改寬度：無頭顯示只用 `size=` 腳本。
