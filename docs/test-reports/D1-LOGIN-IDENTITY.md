# 測試報告：D1-LOGIN-IDENTITY

- **Issue／PR：** issue #180，PR #181（head `552464f`）
- **Review：** PASS（PR #181 留言）
- **合併 commit：** `c721af7`（`tools/issue.py merge 181`）
- **版號線：** v0.4.0
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-15

## 改動檔案（合併 commit 相對 main）

```
 docs/usage.md | 28 ++++++++++++++++------------
 1 file changed, 16 insertions(+), 12 deletions(-)
```

只有文件。`docs/usage.md` 2.1 節改寫：`--from-browser` 要貼上 `DTCI-DISNEYPLUS.WEB-PROD.token` 的 `refresh_token`（決定 81）。決定 81 撤回決定 80。PR 只有這 1 個 commit，沒有改程式。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| 合併與 push | `tools/issue.py merge 181` | `MERGED PR #181 (D1-LOGIN-IDENTITY) as c721af7; pushed main` |
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 417 passed，2 ignored，0 failed（和合併前相同） |
| clippy | `cargo clippy --release --locked --all-targets -- -D warnings`（platform-merge） | exit 0 |
| 文件寫法 | `node ~/.claude/skills/sttc/scripts/sttc_lint.mjs docs/usage.md` | `0 finding(s)` |
| 登入資料 | `rg 'credential\|token=\|eyJ' docs/usage.md` | 0 筆 |

- 合併經 `tools/lowload.sh --max 99` 取得 `nfperf.lock` 後執行（等待 869 s）。
- 只有文件，沒有跑 regress。

## 沒有驗證的項目

- issue #180 的驗收條件 1～3 是程式的測試（決定 80 的 identity token）。這個 PR 依決定 81 只改文件，條件以 review 的判定為準。
- 真實帳號的 `--from-browser`：lead 安排實測。

## 交給 qa

- 照 issue #180 與 review 的判定。
