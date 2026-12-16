# 測試報告：R-UXNAV

- **Issue／PR：** issue #246，PR #247（head `16ae72e`）
- **Review：** 第 2 輪 PASS（issue #246 lead 留言）
- **合併 commit：** `c986454`（`tools/issue.py merge 247 --force`）
- **版號線：** 不排版號（研究任務，lead 決定 94）
- **日期：** 2026-12-16

## 改動檔案

```
 docs/ux-flow/research-nav.md | 390 +++++++++++++++++++++++++++++++++++++++++++
 1 file changed, 390 insertions(+)
```

只新增 1 份研究文件。合併 commit 沒有改其他檔案。

## 檢查程序

1. 合併前確認 PR head 是 `16ae72e`。
2. lead 在 issue #246 核准 `--force`，只豁免版本範圍。其他檢查照常。
3. 合併經 `tools/lowload.sh --max 99 --hold 1` 取得 `nfperf.lock` 後執行（等待 1 s）。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build、test、clippy | `tools/issue.py merge 247 --force`（platform-merge） | 都通過。lib 587 passed，4 ignored，0 failed。`omniplay` 執行檔 19 passed。log `docs/test-reports/.merge-PR-247.log` |
| 合併與 push | 同上 | `MERGED PR #247 (R-UXNAV) as c986454; pushed main` |
| docs | `sttc_lint docs/ux-flow/research-nav.md` | 0 筆 |
| 登入狀態字串 | `rg -c 'eyJ\|Bearer\|NetflixId\|SecureNetflixId\|hmac=\|psid='` | 0 筆 |

- 程式碼沒有改，不跑 regress 與 `--fake` 實測。

## 沒有驗證的項目

- 研究內容的正確性：以 review 為準。
- 依 lead 留言，合併後通知 lead 與 pm，不交給 qa。
