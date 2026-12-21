# qa 報告：TD-NF-FETCHMORE-ID

- **Issue：** #376（PR #377）
- **說明：** 合併時沒有 qa 報告。本檔從 v0.6.0-rc.1 的 rc 確認開始。

## v0.6.0-rc.1

- **版本：** v0.6.0-rc.1（`ac350aa67`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `cfbbd0cc7c7c384a`）
- **判定：** PASS
- **日期：** 2026-12-21
- **方式：** 照 `handoff/RC-v0.6.0-pm.md` 第 2 節第 4 點，確認 rc.1 的測試存在並通過。

| 項目 | 判定 | 證據 |
|---|---|---|
| `persistedQuery` 是新的 id 與版本 102 | PASS | `docs/releases/v0.6.0-rc.1.log`：`test catalog_pinot::tests::fetch_more_request ... ok`。rc.1 的 `src/catalog_pinot.rs` 第 29 行 `FETCH_MORE_ID` 是 `23353d4c-804d-4494-8461-d534c2761004` |
| review N2：讀 qa 報告到下一個 `## ` 為止 | PASS | 同一個 log：`test catalog_pinot::tests::report_section_ends_at_next_heading ... ok` |
| 帳號確認 | PASS | 同一天 rc.1 的 Netflix `browse`（RC-v0.6.0-NF）：`pinot cache: read from models.graphql assignment`，Netflix 首頁 `rows=20`，`pinot failed` 0 行，`pinot errors` 0 行 |
