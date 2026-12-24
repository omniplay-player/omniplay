# 測試報告：X1-WIN-RELEASE-EXE

- **Issue／PR：** issue #628，PR #641（分支 `X1-WIN-RELEASE-EXE`，head `29632308`）
- **Review：** PASS（head `29632308`）。含 workflow 的 3 項檢查（不引用 `secrets.`、不用 `pull_request_target`、`permissions` 維持 `contents: read`）
- **合併 commit：** `afaf612e`
- **版號線：** 0.20.0 目標任務。決定 189：Windows 線優先。不 pick
- **日期：** 2026-12-24

## 改動檔案（合併 commit 相對 main）

```
 .github/workflows/build.yml |  2 ++
 tools/release.py            | 85 ++++++++++++++++++++++++++++++++++++++-------
 tools/test_release.py       | 79 +++++++++++++++++++++++++++++++++++++++++
 3 files changed, 154 insertions(+), 12 deletions(-)
```

- `release.py promote` 用 tag commit 找 CI 的 run，下載 Windows 的 exe 與 zip，連同 `SHA256SUMS` 附到 GitHub Release。找不到或 `headSha` 不符時印 `PROMOTE WAIT`，結束碼 2，不打 tag。
- `build.yml` 加 `tags: ['v*']` 與 `workflow_dispatch:` 觸發（lead 在 issue #628 的決定）。

## 檢查程序

決定 191（`docs/process/autoflow.md` 第 4.4 節）：TD-CI-MERGE-FLOW 完成前照 `tools/issue.py merge` 做。改動不在播放、解碼、CDM 路徑，不跑本機 regress。

1. 確認 PR head 是 `29632308`，最新 review 是 PASS，head 相同。用 `git merge-tree` 確認和 main 沒有衝突。
2. 確認 PR 的 Actions 都通過。
3. `tools/lowload.sh --max 99 --hold 1 -- tools/issue.py merge 641`：在 `../wt/platform-merge` 合併最新 main，`cargo build`、`cargo test`、`cargo clippy`，通過後在主 tree 合併、push。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| PR 的 Actions | `gh pr checks 641` | `linux` pass（8m50s），`windows` pass（7m37s）。linux job 含 Python 工具的測試 |
| build、test、clippy | 第 3 步 | 通過。主要的測試 `1355 passed; 0 failed; 4 ignored` |
| 負載 | `tools/lowload.sh` | `load_max=105.61`，`lowload=0`（決定 79：測試通過即可用） |
| 合併與 push | 第 3 步 | `afaf612e`，已 push main。作者都是 `wusung` |
| regress | — | 不跑（決定 191 第 4 點） |

## 其他

- 審查的小問題（不擋）：`PROMOTE WAIT` 的補救指令把 `rc.N` 印成字面文字，可以改成實際的 rc tag。
- 第 1 次真的 promote（附 Windows 檔）要等下一個 rc tag 推上去、CI 在 tag commit 建出 artifact 之後。
