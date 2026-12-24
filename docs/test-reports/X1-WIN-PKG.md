# 測試報告：X1-WIN-PKG

- **Issue／PR：** issue #624，PR #626（分支 `X1-WIN-PKG`，head `f97c37c0`）
- **Review：** PASS（head `f97c37c0`）。含 workflow 的 3 項檢查（不引用 `secrets.`、不用 `pull_request_target`、`permissions` 維持 `contents: read`）
- **合併 commit：** `133bce37`
- **版號線：** 0.20.0 目標任務。決定 189：Windows 線優先。不 pick
- **日期：** 2026-12-24

## 改動檔案（合併 commit 相對 main）

```
 .gitattributes              |  1 +
 .github/workflows/build.yml | 27 +++++++++++++++++++++++++++
 assets/windows/README.txt   | 31 +++++++++++++++++++++++++++++++
 docs/usage.md               |  2 +-
 4 files changed, 60 insertions(+), 1 deletion(-)
```

- windows job 新增 artifact `omniplay-windows-zip`：zip 內只有 `omniplay.exe` 與 `README.txt`。job 解開 zip 後執行 `omniplay.exe --version`，commit 不符時失敗。

## 檢查程序

決定 191（`docs/process/autoflow.md` 第 4.4 節）：TD-CI-MERGE-FLOW 完成前照 `tools/issue.py merge` 做。改動不在播放、解碼、CDM 路徑，不跑本機 regress。zip 的內容與 `--version` 的比對看 PR 的 windows job。

1. 確認 PR head 是 `f97c37c0`，最新 review 是 PASS，head 相同。用 `git merge-tree` 確認和 main 沒有衝突。
2. 確認 PR 的 Actions 都通過。
3. `tools/lowload.sh --max 99 --hold 1 -- tools/issue.py merge 626`：在 `../wt/platform-merge` 合併最新 main，`cargo build`、`cargo test`、`cargo clippy`，通過後在主 tree 合併、push。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| PR 的 Actions | `gh pr checks 626` | `linux` pass（9m20s），`windows` pass（7m53s） |
| windows job 的 zip 檢查 | CI 紀錄（審查引用） | `Get-ChildItem` 只有 `omniplay.exe`、`README.txt`。`--version` 輸出 `omniplay 0.1.0 (390764de)` |
| build、test、clippy | 第 3 步 | 通過。主要的測試 `1355 passed; 0 failed; 4 ignored` |
| 負載 | `tools/lowload.sh` | `load_max=114.80`，`lowload=0`（決定 79：測試通過即可用） |
| 合併與 push | 第 3 步 | `133bce37`，已 push main。作者都是 `wusung` |
| regress | — | 不跑（決定 191 第 4 點） |
