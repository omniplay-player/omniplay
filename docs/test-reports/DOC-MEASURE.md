# 測試報告：DOC-MEASURE

- **Issue／PR：** issue #75，PR #76（head `de49524`）
- **Review：** 第 2 輪 PASS（PR #76 留言）。第 7 節「待決定」的 6 項不擋合併，已由 lead 決定 53 處理
- **合併 commit：** `77987dd`（`tools/issue.py merge 76`，父 commit `89cd2c5`）
- **版號線：** v0.3.0
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-14

## 改動檔案（合併 commit 相對 main）

```
 docs/workflow/measure.md | 202 +++++++++++++++++++++++++++++++++++++++
 1 file changed, 202 insertions(+)
```

只有文件。

## 檢查程序

1. 確認主 tree 暫存區是空的，而且沒有進行中的合併。
2. 執行 `tools/issue.py merge 76`。
3. 在主 tree 跑 sttc lint，並抽查文件中的選項與欄位名稱是否在腳本中。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 255 passed，1 ignored，另 1 passed，0 failed（和合併前相同） |
| 合併與 push | `tools/issue.py merge 76` | `MERGED PR #76 (DOC-MEASURE) as 77987dd; pushed main` |
| 驗收條件 5（一行試播） | `node ~/.claude/skills/sttc/scripts/sttc_lint.mjs docs/workflow/measure.md` | `0 finding(s)` |
| 驗收條件 2（抽查選項） | 文件中每個 `--<選項>` 都用 `rg -F` 到 `tools/*.sh` | 全部找得到 |
| 驗收條件 2（抽查欄位） | 文件中每個 `` `<欄位>=`` 都用 `rg -F` 到 `tools/*.sh` 與 `src` | 全部找得到 |
| 驗收條件 2（工具） | 文件提到的工具 | `headless.sh`、`lowload.sh`、`measure.sh`、`regress.sh` 4 個 |

## 後續

- lead 決定 53 已處理第 7 節的 6 項。pm 判斷是否登錄文件任務，把決定寫進文件。
- 決定 53 第 5 項：`regress.sh` 的 `REQ-PLAY-112` 要改成 REQ-PLAY-102，由 pm 登錄小任務。

## 交給 qa

- 文件任務，沒有可執行的驗收項目。是否需要 qa 核對，由 pm 判定。
