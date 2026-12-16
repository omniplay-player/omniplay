# 測試報告：UX-DETAILS

- **Issue／PR：** issue #224，PR #226（head `52074cd`）
- **Review：** PASS（issue #224 lead 留言）
- **合併 commit：** `8e5dab9`，隨 PR #257（UX-NAV-BAR）合併
- **版號線：** v0.5.0
- **日期：** 2026-12-17

## 合併方式

PR #226 和 main 在 `docs/usage.md`、`src/browse.rs`、`src/disney_catalog.rs` 衝突。`52074cd` 在 UX-NAV-BAR 的 head `1491841` 之內。UX-NAV-BAR 的 merge commit `2c1fd45` 已解這些衝突。依 lead 決定 107 第 4 項，platform 合併 PR #257，本任務一起進 main。GitHub 把 PR #226 標成 merged，issue #224 已關閉。

build、test、clippy、regress 與改動檔案見 `docs/test-reports/UX-NAV-BAR.md`。

## 結果

用主 tree 的 `tools/headless.sh` 執行合併後的執行檔：`browse --fake tests/fixtures/browse`。暫時的 `HOME` 與 `XDG_*`。腳本取自 PR #226。

| 項目 | 腳本 | 結果 |
|---|---|---|
| 首頁開詳細頁、關閉、再開 | 第 5 排第 3 張，`key=enter`，`key=escape`，`key=enter` | 詳細頁開啟（`id=81124 kind=show`），選集 11 集，播放鍵選第 1 季第 1 集（`resume=false`）。關閉後回到首頁 |
| 選季 | 搜尋「詳細頁」，第 3 張，`tap=1000,369`，`tap=947,424` | 第 1 季 5 集，播放鍵選第 3 集（`resume=true`）。選第 2 季後 `page=episodes ready season=2 count=4` |
| 從頂端列的頁面開詳細頁 | 語言頁 `key=down;key=enter`，`key=escape` | 詳細頁開啟，返回後仍在語言頁 |
| log | 上面 3 個腳本 | 結束碼都是 0。`panic`、`error`、`warn` 0 行（不算 `decode_errors=0`） |

## 沒有驗證的項目

- Disney+ 集的簡介（`visuals.description`，PR #226 標 [不確定]）：要真實帳號，由 qa 實測。
