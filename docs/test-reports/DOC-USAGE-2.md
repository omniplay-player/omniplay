# 測試報告：DOC-USAGE-2

- **Issue／PR：** issue #54，PR #55（head `dfdceaf`）
- **Review：** PASS（PR #55 留言）。2 個 nit（`NFVIEW_FAKE_E123` 的適用範圍、7.1 節按鈕表）交給 B4-FIX
- **合併 commit：** `ec89970`（`tools/issue.py merge 55`，父 commit `a4ca65c`）
- **版號線：** v0.3.0
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-14

## 改動檔案（合併 commit 相對 main）

```
 docs/usage.md | 92 ++++++++++++++++++++++++++++++++++++++++++++++++++---------
 1 file changed, 79 insertions(+), 13 deletions(-)
```

只有文件，沒有程式碼。

## 檢查程序

1. 確認主 tree 暫存區是空的，而且沒有進行中的合併。
2. 執行 `tools/issue.py merge 55`。
3. 在主 tree 跑 sttc lint，抽查驗收條件 3、5。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 243 passed，1 ignored，另 1 passed，0 failed（和合併前相同） |
| 合併與 push | `tools/issue.py merge 55` | `MERGED PR #55 (DOC-USAGE-2) as ec89970; pushed main` |
| 驗收條件 4（一行試播） | `node ~/.claude/skills/sttc/scripts/sttc_lint.mjs docs/usage.md` | `0 finding(s)` |
| 驗收條件 3（抽查） | 文件內含中文的 code span 逐則 `rg -F '<字串>' src` | 15 則中 13 則逐字找得到。另 2 則（`重試（7 秒）`、`7 秒後重試`）是 `src/ui.rs:1244-1245` 的 format 字串代入 7 秒的例子，文件寫明是例子 |
| 驗收條件 5（抽查） | `rg '!\[\|\.png\|\.svg' docs/usage.md` | 沒有圖片 |

## 交給 qa

- 文件任務，沒有可執行的驗收項目。是否需要 qa 核對，由 pm 判定。
