# 測試報告：DEF-EXIT-SEGV

- **分支：** `DEF-EXIT-SEGV`（`9a25925`，triage）
- **Review：** PASS，見 `handoff/DEF-EXIT-SEGV-review.md`
- **合併 commit：** `d5f7a99`（`git merge --no-ff DEF-EXIT-SEGV`，父 commit `0d7a39e`）
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-14

## 改動檔案

```
 src/bin/nfplay.rs |  4 +++-
 src/netflix.rs    |  6 ++++--
 src/player.rs     | 26 +++++++++++++++++++++-----
 3 files changed, 28 insertions(+), 8 deletions(-)
```

合併沒有衝突。

## 檢查程序

1. 執行 `git merge --no-ff --no-commit DEF-EXIT-SEGV`。
2. 執行 `cargo build --release` 與 `cargo test`。
3. 執行無頭冒煙測試 3 次，比對執行前後的 core dump 數。
4. 都通過後，commit 合併。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release` | exit 0。有 2 個既有警告，在 `src/player.rs`（unused_mut、unused_unsafe） |
| test | `cargo test` | exit 0。lib 25 passed，0 failed。本分支沒有新增單元測試 |
| 冒煙測試 | `./target/release/nfplay test-play vo=null ao=null length=2`，3 次 | 3 次都 exit 0 |
| core dump | `coredumpctl list nfplay --no-legend \| wc -l` | 執行前 8，執行後 8，沒有新項目 |

無頭短播在修正前也很少崩潰（triage 記錄 8 次都 exit 0）。所以這個冒煙測試只能確認沒有退步，不能證明缺陷已修好。

## 交給 qa

- 依 `handoff/DEF-EXIT-SEGV.md` 的驗收條件實測：
  1. `nfplay test-play` 用 vo=gpu 播到結束，或中途按 q，各 5 次。exit code 都是 0，`coredumpctl list nfplay` 沒有新項目。
  2. `nfplay play <Netflix id>` 按 q 結束：印出 `license released`，exit 0，沒有新 core。
- review 的建議 4（ctrlc handler 在 mpv handle 釋放後可能 use-after-free）是既有問題，建議另開缺陷單。
- worktree `../wt/DEF-EXIT-SEGV-triage/netflix-linux-poc` 屬於 triage，platform 沒有刪除。
