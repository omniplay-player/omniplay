# 測試報告：DOC-USAGE

- **Issue／PR：** issue #46，PR #47（head `de40282`）
- **Review：** PASS（PR #47 留言）
- **合併 commit：** `9a97c30`（`tools/issue.py merge 47`，父 commit `45a1fa3`）
- **版號線：** v0.3.0
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-14

## 改動檔案（合併 commit 相對 main）

```
 docs/usage.md | 312 ++++++++++++++++++++++++++++++++++++++++++++++++++++++++++
 1 file changed, 312 insertions(+)
```

只有文件，沒有程式碼，沒有新增相依套件。

## 檢查程序

1. 確認主 tree 暫存區是空的，而且沒有進行中的合併。
2. 執行 `tools/issue.py merge 47`。
3. 在主 tree 跑 sttc lint，並抽查驗收條件 1、3、5。不執行播放、瀏覽、登入指令。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 225 passed，1 ignored，另 1 passed，0 failed（和合併前相同） |
| 合併與 push | `tools/issue.py merge 47` | `MERGED PR #47 (DOC-USAGE) as 9a97c30; pushed main` |
| 驗收條件 4（一行試播） | `node ~/.claude/skills/sttc/scripts/sttc_lint.mjs docs/usage.md` | `0 finding(s)`，exit 0 |
| 驗收條件 1（抽查） | `./target/release/nfview help` | 文件提到的 `browse`、`catalog`、`help`、`play`、`test-play` 都在 help 輸出中 |
| 驗收條件 3（抽查） | 文件內含中文的 code span 逐則 `rg -F '<字串>' src` | 10 則都找得到。另 1 則是雙反引號 span 的解析誤判，不算 |
| 驗收條件 5（抽查） | `rg 'cookie\|token\|key'`、`rg '!\[\|\.png\|\.svg'` | 只有 cookie 的名稱與存放位置，沒有值。沒有圖片。服務名稱只用文字 |

## 交給 qa

- 文件任務，沒有可執行的驗收項目。是否需要 qa 核對，由 pm 判定。
