# 測試報告：UX-HOME

- **Issue／PR：** issue #219，PR #220（head `1e670f4`）
- **Review：** PASS（issue #219 lead 留言）
- **合併 commit：** `8e5dab9`，隨 PR #257（UX-NAV-BAR）合併
- **版號線：** v0.5.0
- **日期：** 2026-12-17

## 合併方式

PR #220 和 main 在 `docs/usage.md`、`src/browse.rs`、`src/disney_catalog.rs` 衝突。`1e670f4` 在 UX-NAV-BAR 的 head `1491841` 之內。UX-NAV-BAR 的 merge commit `2c1fd45` 已解這些衝突。依 lead 決定 107 第 4 項，platform 合併 PR #257，本任務一起進 main。GitHub 把 PR #220 標成 merged，issue #219 已關閉。

build、test、clippy、regress 與改動檔案見 `docs/test-reports/UX-NAV-BAR.md`。

## 結果

用主 tree 的 `tools/headless.sh` 執行合併後的執行檔：`browse --fake tests/fixtures/browse`。暫時的 `HOME` 與 `XDG_*`。腳本取自 PR #220。

| 項目 | 腳本 | 結果 |
|---|---|---|
| 主打區「更多資訊」 | `5:key=up;5.3:key=right;6:key=enter` | `focus billboard=play`，`focus billboard=info`，`billboard info id=81005`。詳細頁開啟（`kind=movie`），509 ms ready |
| 排的箭頭 | `hover=640,500`，`tap=1266,517` 2 次，`tap=14,517` | `row=0 arrow=right left=4` 等，排往左右捲動 |
| 頂端列 | `tap=148,26`、`252`、`52` | 開啟節目、最新熱門，再回到首頁（`page=home top`） |
| log | 上面 3 個腳本 | 結束碼都是 0。`panic`、`error`、`warn` 0 行（不算 `decode_errors=0`） |

## 沒有驗證的項目

- 真實帳號的主打區：由 qa 實測。
