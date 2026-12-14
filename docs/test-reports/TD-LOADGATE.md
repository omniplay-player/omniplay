# 測試報告：TD-LOADGATE

- **Issue／PR：** issue #73，PR #74（head `2410e0b`）
- **Review：** 第 2 輪 PASS（PR #74 留言）
- **合併 commit：** `b502547`（`tools/issue.py merge 74`，父 commit `e8e196a`）
- **版號線：** v0.3.0
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-14

## 改動檔案（合併 commit 相對 main）

```
 tools/lowload.sh | 167 +++++++++++++++++++++++++++++++++++++++++++++++
 1 file changed, 167 insertions(+)
```

## 檢查程序

1. 確認主 tree 暫存區是空的，而且沒有進行中的合併。
2. 執行 `tools/issue.py merge 74`。
3. 在主 tree 執行驗收條件 2～5。現在的 load 約 18～27，所以驗收條件 3、4 用 `--max 100 --hold 2` 驗證流程（issue 允許）。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 255 passed，1 ignored，另 1 passed，0 failed（和合併前相同） |
| 合併與 push | `tools/issue.py merge 74` | `MERGED PR #74 (TD-LOADGATE) as b502547; pushed main` |
| 驗收條件 1 | 讀 `tools/lowload.sh` 開頭 | 用法、預設值（`--max 4`、`--hold 30`、`--wait 3600`、鎖檔）、逾時與訊號的行為都寫在開頭 |
| 驗收條件 3（一行試播） | `tools/lowload.sh --max 100 --hold 2 -- sh -c 'exit 3'` | `lowload: load_start=18.43 load_end=18.43 load_max=18.43 lowload=1 waited=97`，rc=3 |
| 驗收條件 2 | `tools/lowload.sh --max 1 --hold 2 --wait 10 -- sh -c 'echo SHOULD-NOT-RUN'` | `timeout waited=10 load=26.02`，rc=124。指令沒有執行 |
| 驗收條件 4 | `yes` 在背景執行，`tools/lowload.sh --max 100 --hold 2 -- tools/measure.sh '^yes' 10` | `measure.sh` 輸出正常（`samples=10 partial=0`），`lowload: load_start=26.02 load_end=27.03 load_max=27.03 lowload=1 waited=2`，rc=0。沒有殘留的 `yes` |
| 驗收條件 5 | `shellcheck tools/lowload.sh` | 沒有警告 |

- 驗收條件 3 的 `waited=97`：預設鎖檔 `~/.cache/nfperf.lock` 當時有其他量測在用，等鎖的時間也算進 `waited`。這是腳本開頭寫明的行為。

## 之後的用法

- lead 決定 51：量測任務改用 `tools/lowload.sh` 包 `measure.sh` 與 `regress.sh`。
- `lowload=0` 的量測結果不能用。

## 交給 qa

- 工具任務，沒有播放的驗收項目。是否需要 qa 核對，由 pm 判定。
