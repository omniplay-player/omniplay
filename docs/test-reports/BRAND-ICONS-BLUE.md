# 測試報告：BRAND-ICONS-BLUE

- **Issue／PR：** issue #292，PR #294（head `a4efe95`）
- **Review：** PASS（issue #292 lead 留言）
- **合併 commit：** `b4279d6`（`tools/issue.py merge 294 --force`）
- **版號線：** 文件任務，不列入版本（lead 依決定 100、92 豁免版本範圍檢查）
- **日期：** 2026-12-17

## 改動檔案（合併 commit 相對 main）

```
 32 files changed, 516 insertions(+), 75 deletions(-)
```

- 新增 30 個 SVG：5 種風格各 6 個，在 `docs/brand/<風格>/blue/`。
- 新增 `docs/brand/gen_blue.py`。
- 修改 `docs/brand/index.html`。

藍色版只換配色，造型不變。

## 檢查程序

1. 合併前確認 PR head 是 `a4efe95`。`git merge-tree` 對 main 沒有衝突。
2. 第 1 次執行 `tools/issue.py merge 294`：`ISSUE FAIL BRAND-ICONS-BLUE is not a target of v0.5.0 and the line is not cut yet`。lead 已在派工時寫明豁免，所以加 `--force` 再執行。
3. 在 scratchpad 執行 `python3 -I docs/brand/gen_blue.py <暫存>`，和 repo 的檔案逐一比較。
4. 在主 tree 照 PR #294 驗收 2、3 執行 `rg`。
5. 用 `google-chrome-stable --headless=new` 把 `docs/brand/index.html` 存成 PNG，寬 1440 與 400。用暫時的設定目錄，視窗不開在桌面。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| build、test、clippy | `tools/issue.py merge 294 --force`（platform-merge） | 都通過。lib 736 passed，4 ignored，0 failed。`omniplay` 執行檔 23 passed。log `docs/test-reports/.merge-PR-294.log` |
| 合併與 push | 同上 | `MERGED PR #294 (BRAND-ICONS-BLUE) as b4279d6; pushed main` |
| 驗收 1：檔案 | `fd -p 'docs/brand/.*/blue/.*\.svg$'` | 30 個 |
| 重新產生 | `gen_blue.py` | 30 個 SVG 與 `index.html` 都和 repo 的檔案相同（`cmp`） |
| 驗收 2：外部資源 | `rg -n 'https?://\|@import\|<link\|<script src' docs/brand/`，去掉 SVG 的 `xmlns` | 0 行 |
| 驗收 3：服務名稱 | `rg -in 'netflix\|disney\|youtube' docs/brand/` | 0 行 |
| 色碼 | `rg -o '#[0-9A-Fa-f]{6}'`（`*/blue/`） | 14 個：`#007FBD #071421 #075FD2 #091827 #0B6DFF #112B43 #29475B #2CCAD8 #53D8CE #67AAFF #67E8D8 #B8DFF4 #E6F6FF #EEF9FF` |
| 頁面 | 寬 1440 的 PNG | 色碼區、小尺寸檢查表（5 種風格，原版與藍色版，4 種底色）、各風格的原版與藍色版並排，都正常顯示 |

這次沒有改 `src`，執行檔不變，所以沒有執行 regress。

## 沒有驗證的項目

- 配色的設計判斷：由使用者決定。
