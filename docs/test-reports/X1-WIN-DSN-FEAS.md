# 測試報告：X1-WIN-DSN-FEAS（第 1 步）

- **Issue／PR：** issue #627，PR #629（分支 `X1-WIN-DSN-FEAS`，head `e153a995`）
- **Review：** PASS（head `e153a995`）
- **合併 commit：** `c43252d4`
- **版號線：** 0.20.0 目標任務（只當合併閘門）。決定 189：Windows 線優先。不 pick
- **日期：** 2026-12-24

## 改動檔案（合併 commit 相對 main）

```
 docs/platforms/windows/disney-feas.md | 72 +++++++++++++++++++++++++++++++++++
 1 file changed, 72 insertions(+)
```

- Disney+ 在 Windows 路徑 B（Media Foundation 加 PlayReady）的可行性，第 1 步：公開 SDK 設定的 license 端點、challenge 格式、裝置欄位名稱。
- 審查結論：設定中有 PlayReady 端點。第 2 步（網頁版觀察）由 win-lead 另開 PR。

## 檢查程序

決定 186 與 191（`docs/process/autoflow.md` 第 4.2、4.4 節）：只改 `docs/` 的 PR 不跑 `cargo build`、`cargo test`、`tools/regress.sh`。測試結果看 PR 的 CI。

1. 確認 PR head 是 `e153a995`，最新 review 是 PASS，head 相同。用 `git merge-tree` 確認和 main 沒有衝突。
2. 確認改動只在 `docs/`。目標任務行有 X1-WIN-DSN-FEAS。
3. 確認 PR 的 Actions 都通過。
4. 在主 tree 合併（`Merge branch 'X1-WIN-DSN-FEAS'`），檢查作者與本機路徑後 push。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| PR 的 Actions | `gh pr checks 629` | `linux` pass（9m21s），`windows` pass（7m43s） |
| 合併與 push | 第 4 步 | `c43252d4`，已 push main。作者都是 `wusung`。PR 狀態是 MERGED，issue #627 已關閉 |
