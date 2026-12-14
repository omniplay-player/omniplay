# 測試報告：DEF-BRAND-TEXT

- **Issue／PR：** issue #63，PR #64（head `f4b8f2b`）
- **Review：** PASS（PR #64 留言）。本任務也處理了 DEF-BROWSE-CTRLC review nit N1（`interrupt.rs` 的 module doc）
- **合併 commit：** `40ff104`（`tools/issue.py merge 64`，父 commit `3bb7092`）
- **版號線：** v0.3.0
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-14

## 改動檔案（合併 commit 相對 main）

```
 docs/usage.md                     | 10 ++++++----
 src/bin/nfview/commands/browse.rs |  2 +-
 src/bin/nfview/commands/play.rs   |  6 +++---
 src/interrupt.rs                  |  7 +++++--
 4 files changed, 15 insertions(+), 10 deletions(-)
```

沒有新增相依套件。

## 檢查程序

1. 確認主 tree 暫存區是空的，而且沒有進行中的合併。
2. 執行 `tools/issue.py merge 64`。
3. 在主 tree 跑一行試播、sttc lint、文件字串對照，並在暫存 HOME 下執行 1 次 `play`。不播 Netflix，不登入。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 255 passed，1 ignored，另 1 passed，0 failed（和合併前相同） |
| 合併與 push | `tools/issue.py merge 64` | `MERGED PR #64 (DEF-BRAND-TEXT) as 40ff104; pushed main` |
| 驗收條件 1（一行試播） | `rg -n '[\p{Han}].*Netflix\|Netflix.*[\p{Han}]' src` | 0 筆（rg 結束碼 1） |
| 驗收條件 2 | 改動的 4 則訊息（見下方 diff） | 都保留原因與動作，只刪除服務名稱 |
| 驗收條件 3 | 文件內含中文的 code span 逐則 `rg -F` 到 `src` | 15 則中 13 則逐字找得到。另 2 則是 `src/ui.rs` format 字串代入 7 秒的例子（同 DOC-USAGE-2） |
| 驗收條件 3 | `node ~/.claude/skills/sttc/scripts/sttc_lint.mjs docs/usage.md` | `0 finding(s)` |
| 實際訊息 | `HOME=<暫存目錄> tools/headless.sh ./target/release/nfview play 81205851` | exit 1。`Error: 需要登入：找不到登入資料。請先執行 nfplay login，再重新播放。`，和 `docs/usage.md:329` 逐字相同 |

訊息改動：

```
- 無法和 Netflix 建立播放連線。請檢查網路後重新播放。
+ 無法建立播放連線。請檢查網路後重新播放。
- 需要登入：找不到 Netflix 登入資料。請先執行 nfplay login，再重新播放。
+ 需要登入：找不到登入資料。請先執行 nfplay login，再重新播放。
- 無法連線到 Netflix，或登入已失效。請檢查網路；仍然失敗時，執行 nfplay login 重新登入。
+ 無法連線到服務，或登入已失效。請檢查網路；仍然失敗時，執行 nfplay login 重新登入。
```

第 1 則在 `play.rs` 有 2 處，在 `browse.rs` 有 1 處。

## 交給 qa

- 用真實帳號播放失敗時（網路中斷、登入失效），確認畫面的訊息沒有服務名稱。要經 lead 的租約。
