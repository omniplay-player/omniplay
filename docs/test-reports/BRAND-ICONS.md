# 測試報告：BRAND-ICONS

- **Issue／PR：** issue #233，PR #234（head `6c235a9`）
- **Review：** 第 2 輪 PASS（issue #233 lead 留言）
- **合併 commit：** `e58560a`（`tools/issue.py merge 234 --force`）
- **版號線：** 不排版號（設計稿，不在執行檔內）
- **日期：** 2026-12-16

## 改動檔案

- 只新增 `docs/brand/` 下的 32 個檔案：`index.html`、`gen.py`，與 5 種風格（`aurora`、`facet`、`orbit`、`retro`、`sketch`）各 6 個 SVG。
- 合併 commit 相對 main 沒有改 `docs/brand/` 以外的檔案。

## 檢查程序

1. 合併前確認 PR head 是 `6c235a9`。
2. 合併經 `tools/lowload.sh --max 99 --hold 1` 取得 `nfperf.lock` 後執行（等待 1 s）。
3. 第 1 次執行沒有 `--force`，版本範圍檢查拒絕。lead 決定 100（`25db08d`）寫明合併時豁免版本範圍，同決定 92，所以加 `--force` 再執行。其他檢查照常。
4. 合併前用 `git archive 6c235a9` 取出 `docs/brand/` 檢查，合併後在主 tree 再檢查 1 次。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build、test、clippy | `tools/issue.py merge 234 --force`（platform-merge） | 都通過。lib 559 passed，3 ignored，0 failed。`omniplay` 執行檔 19 passed。log `docs/test-reports/.merge-PR-234.log` |
| 合併與 push | 同上 | `MERGED PR #234 (BRAND-ICONS) as e58560a; pushed main` |
| 外部資源 | `rg -n 'https?://\|@import\|<link\|<script src' docs/brand/`，去掉 `xmlns` | 0 筆。網址只出現在 SVG 的 `xmlns` 命名空間 |
| 服務名稱 | `rg -in 'netflix\|disney\|youtube' docs/brand/` | 0 筆 |
| 一行試播 | `rg -c '<svg' docs/brand/index.html` | 17 |
| 檔案數 | `fd -t f . docs/brand` | 32 |

- 程式碼沒有改，不跑 regress 與 `--fake` 實測。

## 沒有驗證的項目

- 設計是否和各服務的標誌不像、寬版與窄版的版面：以 review 與 PR 的截圖為準。
- 依 backlog，這是文件任務，不交給 qa。pm 依 review 與頁面判定。
