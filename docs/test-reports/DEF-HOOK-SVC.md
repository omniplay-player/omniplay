# 測試報告：DEF-HOOK-SVC

- **Issue／PR：** issue #175，PR #177（head `f918717`）
- **Review：** 第 2 輪 PASS（PR #177 留言）
- **合併 commit：** `1ff42b5`（`tools/issue.py merge 177`）
- **版號線：** v0.4.0
- **工具鏈：** rustc 1.100.1，cargo 1.100.1，Python 3.14.10
- **日期：** 2026-12-15

## 改動檔案（合併 commit 相對 main）

```
 tools/hooks/display_guard.py      | 107 +++++++++++++++++++++++++++++---------
 tools/hooks/test_display_guard.py |  97 +++++++++++++++++++++++++++++++++-
 2 files changed, 179 insertions(+), 25 deletions(-)
```

播放 hook 的服務判斷和 player 一致：參數先整理再判斷網域。只有確定是公開測試內容或 `--fake` 時放行，其他情況要租約（M4 review 觀察 1）。只改 `tools/hooks/`，沒有改 Rust 程式。

## 檢查程序

1. 合併經 `tools/lowload.sh --max 99` 取得 `nfperf.lock` 後執行（等待 259 s），再執行 `tools/issue.py merge 177`。
2. 合併後，在主 tree 執行 hook 與租約工具的測試。用暫時的 `NF_LEASE_DIR` 與 `HERDR_PANE_ID`。
3. 沒有播放任何服務的內容，沒有發放或歸還租約。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 417 passed，2 ignored，0 failed（和合併前相同） |
| clippy | `cargo clippy --release --locked --all-targets -- -D warnings`（platform-merge） | exit 0 |
| 合併與 push | `tools/issue.py merge 177` | `MERGED PR #177 (DEF-HOOK-SVC) as 1ff42b5; pushed main` |
| 條件 1：hook | `python3 -I tools/hooks/test_display_guard.py` | `Ran 21 tests`，`OK`（M4 合併時 18） |
| 條件 2：租約工具 | `NF_LEASE_DIR=<暫時目錄> python3 -I tools/test_nflease.py` | `Ran 9 tests`，`OK` |
| 真的狀態檔 | `stat ~/.local/state/nfplay/lease.json` | 修改時間 08:40:32，沒有改變 |

- 新的 hook 已在主 tree 生效。
- 沒有改 Rust 程式，所以沒有跑 regress。

## 沒有驗證的項目

- 條件 1 各案例的個別結果：以 `test_display_guard.py` 的 21 個測試與 review 為準。案例如下：
  - 百分比編碼的網域、大寫網域。
  - 前導空白或 Tab 的 entity id。
  - `%zz`、空 host、`127.0.0.1`。
  - 租約和服務不符。

## 交給 qa

- 照 issue #175 的驗收條件。
- `handoff/NETFLIX-SESSION.md` 的已知缺口一節由 lead 更新。
