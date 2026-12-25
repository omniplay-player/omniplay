# 測試報告：X1-WIN-INSTALL-DOC

- **Issue／PR：** issue #638，PR #642（分支 `X1-WIN-INSTALL-DOC`，head `500be1e6`）
- **Review：** PASS（head `500be1e6`）
- **合併 commit：** `ac6d23ec`
- **版號線：** 0.20.0 目標任務。決定 189：Windows 線優先。不 pick
- **日期：** 2026-12-24

## 改動檔案（合併 commit 相對 main）

```
 assets/windows/README.txt         |  1 +
 docs/platforms/windows/install.md | 76 +++++++++++++++++++++++++++++++++++++++
 2 files changed, 77 insertions(+)
```

- Windows 版的完整安裝說明：取得檔案、第 1 次啟動、SmartScreen、資料夾、更新、移除、目前的限制。zip 內的 `README.txt` 加 1 行指向它。

## 檢查程序

決定 191（`docs/process/autoflow.md` 第 4.4 節）：TD-CI-MERGE-FLOW 完成前照 `tools/issue.py merge` 做。`assets/` 不在決定 186 的文件與工具範圍內，所以照一般流程合併。不跑本機 regress。

1. 確認 PR head 是 `500be1e6`，最新 review 是 PASS，head 相同。用 `git merge-tree` 確認和 main 沒有衝突。
2. 確認 PR 的 Actions 都通過。
3. `tools/lowload.sh --max 99 --hold 1 -- tools/issue.py merge 642`：在 `../wt/platform-merge` 合併最新 main，`cargo build`、`cargo test`、`cargo clippy`，通過後在主 tree 合併、push。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| PR 的 Actions | `gh pr checks 642` | `linux` pass（8m36s），`windows` pass（5m23s） |
| 文件 lint | 審查引用 | `install.md` 的 sttc lint `0 finding(s)` |
| build、test、clippy | 第 3 步 | 通過。主要的測試 `1355 passed; 0 failed; 4 ignored` |
| 負載 | `tools/lowload.sh` | `load_max=100.95`，`lowload=0`（決定 79：測試通過即可用） |
| 合併與 push | 第 3 步 | `ac6d23ec`，已 push main。作者都是 `wusung` |
