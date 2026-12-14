# 測試報告：TD-RENAME-CRATE

- **Issue／PR：** issue #89，PR #90（head `fae34fe`）
- **Review：** PASS（PR #90 留言）
- **合併 commit：** `d3a56df`（`tools/issue.py merge 90`，父 commit `bea575c`）
- **版號線：** v0.4.0（0.3.0 切線後的第 1 個合併）
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-14

## 改動檔案（合併 commit 相對 main）

```
M	Cargo.lock
M	Cargo.toml
M	examples/early_destroy.rs
M	src/bin/nfplay.rs
R094..R100	src/bin/nfview/** -> src/bin/omniplay/**（13 個檔）
 17 files changed, 74 insertions(+), 70 deletions(-)
```

package 與 lib 名稱從 `nfplay` 改成 `omniplay`。`src/bin/nfview/` 改名成 `src/bin/omniplay/`。執行檔名稱仍是 `nfview` 與 `nfplay`。

## 檢查程序

1. 確認主 tree 暫存區是空的，而且沒有進行中的合併。
2. 合併前檢查 PR 分支的基底（`f188899`）之後，main 有沒有新增 `src/bin/nfview/` 的檔案或 `nfplay::`。2 項都沒有（只有文件提到）。
3. 執行 `tools/issue.py merge 90`。
4. 在主 tree 重新 build，檢查驗收條件 1、5，跑 `regress.sh`。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 265 passed，1 ignored，另 1 passed，0 failed（和合併前相同） |
| clippy | `cargo clippy --release --locked --all-targets -- -D warnings`（platform-merge） | exit 0 |
| 合併與 push | `tools/issue.py merge 90` | `MERGED PR #90 (TD-RENAME-CRATE) as d3a56df; pushed main` |
| 驗收條件 1 | `ls target/release/` | 有 `nfview`、`nfplay`，沒有 `omniplay` |
| 驗收條件 5 | `rg -n 'nfplay::' src` | 0 筆 |
| 驗收條件 5 | `git diff --name-status -M d3a56df^1 d3a56df` | `src/bin/nfview/*` 13 個檔都是 R（相似度 94～100%） |
| 驗收條件 4（base） | `tools/lowload.sh --max 4 --wait 600 -- tools/regress.sh --out base.txt --bin ~/.local/bin/nfview-rc` | exit 0。base 是 v0.3.0-rc.1（改名前）。`lowload=1`，load 2.19～3.24 |
| 驗收條件 4（比較） | `tools/lowload.sh --max 4 --wait 600 -- tools/regress.sh --out now.txt --base base.txt` | exit 0，`summary pass=16 diff=0`。但 `lowload=0`（執行中 load 升到 33.71） |

- 第 2 次 regress 的 `lowload=0`。依決定 53，這個結果不能當驗收。16 項都 PASS，只當參考。PR #90 內文有 swe 的 regress 結果。
- 執行檔名稱沒改，所以 `regress.sh`、`headless.sh` 與 hook 照常可以用。

## 交給 qa

- 機械式改名，行為不變。qa 可以在低負載時重跑 `tools/regress.sh --base`，確認 16 項 PASS 且 `lowload=1`。
- lead 接著派 TD-MULTISRC、TD-RENAME-CLI、TD-ONEBIN-SPLIT、TD-RENAME-DIRS、D1-HLS，從 `d3a56df` 之後的 main 開分支。
