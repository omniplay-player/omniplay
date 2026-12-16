# 測試報告：DOC-USAGE-STILL

- **Issue／PR：** issue #265，PR #266（head `ac34510`）
- **Review：** PASS（issue #265 lead 留言）
- **合併 commit：** `4309e6c`（`tools/issue.py merge 266`）
- **版號線：** v0.5.0（文件）
- **日期：** 2026-12-17

## 改動檔案（合併 commit 相對 main）

```
 docs/usage.md | 2 +-
 1 file changed, 1 insertion(+), 1 deletion(-)
```

4.5 節「還在觀看嗎」的條件改成：同一部影集連續播放 3 集，而且這 3 集中沒有按鍵或滑鼠操作。第 1 集可以是手動開始的。程式依據列在 PR #266。

## 檢查程序

1. 合併前確認 PR head 是 `ac34510`。
2. 合併經 `tools/lowload.sh --max 99 --hold 1` 取得 `nfperf.lock` 後執行（等待 58 s），再執行 `tools/issue.py merge 266`。
3. 合併後在主 tree 執行 sttc lint。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build、test、clippy | `tools/issue.py merge 266`（platform-merge） | 都通過。lib 653 passed，`omniplay` 執行檔 20 passed。log `docs/test-reports/.merge-PR-266.log` |
| 合併與 push | 同上 | `MERGED PR #266 (DOC-USAGE-STILL) as 4309e6c; pushed main` |
| docs | `sttc_lint docs/usage.md` | 0 筆（改前 0 筆） |

- 程式碼沒有改，不跑 regress 與 `--fake` 實測。
- 依 issue #265，不 cherry-pick 到 `release/v0.4.0`，不需要 qa。

## 沒有驗證的項目

- 說明和實際畫面是否一致：以 PR #266 列出的程式依據為準。
