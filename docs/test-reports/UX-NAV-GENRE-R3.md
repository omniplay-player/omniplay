# 測試報告：UX-NAV-GENRE-R3

- **Issue／PR：** issue #545，PR #585（分支 `UX-NAV-GENRE-R3`，head `1663ca7f`）
- **Review：** PASS（head `1663ca7f`）
- **合併 commit：** `ed96e02d`
- **版號線：** 0.19.0 的修正（UX-NAV-GENRE Redo 第 6 個修正）。已 pick 到 `release/v0.19.0`（`043bc511`）
- **日期：** 2026-12-24

## 改動檔案（合併 commit 相對 main）

```
 src/catalog.rs       | 17 ++++++++++------
 src/catalog_pinot.rs | 55 +++++++++++++++++++++++++++++-----------------------
 2 files changed, 42 insertions(+), 30 deletions(-)
```

## 檢查程序

決定 191（`docs/process/autoflow.md` 第 4.4 節）：TD-CI-MERGE-FLOW 完成前照 `tools/issue.py merge` 做。改動不在播放、解碼、CDM 路徑，不跑本機 regress。

1. 確認 PR head 是 `1663ca7f`，最新 review 是 PASS，head 相同。用 `git merge-tree` 確認和 main 沒有衝突。
2. 確認 PR 的 Actions 都通過。
3. `tools/lowload.sh --max 99 --hold 1 -- tools/issue.py merge 585`：在 `../wt/platform-merge` 合併最新 main，`cargo build`、`cargo test`、`cargo clippy`，通過後在主 tree 合併、push。
4. `tools/release.py pick 0.19.0 ed96e02d`。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| PR 的 Actions | `gh pr checks 585` | `linux` pass（9m19s），`windows` pass（6m16s） |
| build | `cargo build --release --locked --bins` | 通過 |
| test | `cargo test --release --locked` | 主要的測試：`1355 passed; 0 failed; 4 ignored` |
| clippy | `cargo clippy --release --locked --all-targets -- -D warnings` | 通過 |
| 負載 | `tools/lowload.sh` | `load_max=60.22`，`lowload=1` |
| 合併與 push | 第 3 步 | `ed96e02d`，已 push main。作者都是 `wusung` |
| pick | 第 4 步 | `ed96e02d -> 043bc511` |
| regress | — | 不跑（決定 191 第 4 點） |
