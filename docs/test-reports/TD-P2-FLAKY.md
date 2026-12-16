# 測試報告：TD-P2-FLAKY

- **Issue／PR：** issue #221，PR #222（head `ba0767a`）
- **Review：** PASS（issue #221 lead 留言）
- **合併 commit：** `7e3f636`（`tools/issue.py merge 222`）
- **版號線：** v0.4.0
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-16

## 改動檔案（合併 commit 相對 main）

```
 src/browse.rs | 20 ++++++++++++++++++--
 1 file changed, 18 insertions(+), 2 deletions(-)
```

只改 `browse::tests::fake_profiles_switch_home` 取片名的方法：片名照字母排序，跳過是其他片名一部分的片名。改動都在 `mod tests` 內（5461 行以後，`#[cfg(test)]` 在 3720 行）。產品程式碼不變。

## 檢查程序

1. 合併前確認 PR head 是 `ba0767a`。
2. 合併經 `tools/lowload.sh --max 99 --hold 1` 取得 `nfperf.lock` 後執行（等待 1 s），再執行 `tools/issue.py merge 222`。
3. 用 platform-merge 的 lib 測試執行檔（`37beec6`，程式和 `7e3f636` 相同），以暫時的 `HOME` 與 `XDG_*` 連跑 200 次。
4. 產品程式碼沒有改，所以沒有跑 `browse --fake` 實測與 regress。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 520 passed，3 ignored，0 failed（和合併前相同）。`omniplay` 執行檔 17 passed |
| clippy | `cargo clippy --release --locked --all-targets -- -D warnings`（platform-merge） | exit 0 |
| 合併與 push | `tools/issue.py merge 222` | `MERGED PR #222 (TD-P2-FLAKY) as 7e3f636; pushed main` |
| 連跑 200 次 | `<lib 測試執行檔> browse::tests::fake_profiles_switch_home --exact -q`，迴圈 200 次 | `runs=200 failures=0` |

- 這次的 `load_max=20.73`，本機有不屬於本專案的負載。結果都通過門檻，依決定 79 採用。

## 交給 qa

- 只改測試。照 issue #221 的驗收條件。
