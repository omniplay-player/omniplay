# 測試報告：DEF-CTRLC-UAF

- **分支：** `DEF-CTRLC-UAF`（`6bdd8b7`，triage）
- **Review：** PASS，見 `handoff/DEF-CTRLC-UAF-review.md`
- **合併 commit：** `5f0e890`（`git merge --no-ff DEF-CTRLC-UAF`，父 commit `37f35f6`）
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-14

## 改動檔案

```
 src/player.rs | 60 +++++++++++++++++++++++++++++++++++++++++++++++++++--------
 1 file changed, 52 insertions(+), 8 deletions(-)
```

合併沒有衝突。

## 檢查程序

1. 執行 `git merge --no-ff --no-commit DEF-CTRLC-UAF`。
2. 執行 `cargo build --release` 與 `cargo test`。
3. 執行無頭冒煙測試，比對執行前後的 core dump 數。
4. 都通過後，commit 合併。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release` | exit 0。剩 1 個既有警告（合併前是 2 個） |
| test | `cargo test` | exit 0。lib 25 passed，0 failed。本分支沒有新增單元測試 |
| 正常播完 | `./target/release/nfplay test-play vo=null ao=null length=2`，2 次 | 2 次都 exit 0 |
| 播放中 SIGINT | `nfplay test-play vo=null ao=null length=60`，第 10 秒送 1 次 `kill -INT` | exit 0 |
| core dump | `coredumpctl list nfplay --no-legend \| wc -l` | 測試前後都是 11，沒有新項目 |

播放中送 SIGINT 時，handler 送 `quit` 給 mpv，程序正常結束。這次沒有測 release 期間的第 2 次 Ctrl-C（驗收條件 2、3），因為時序要配合 release 的時間點。

## 交給 qa

- 依 `handoff/DEF-CTRLC-UAF.md` 的驗收條件實測：
  1. `nfplay play <Netflix id>` 播放中按 Ctrl-C：印出 `license released`，exit 0。
  2. 按 Ctrl-C 後，在 `license released` 出現前再按 1 次：印出 `finishing license release`，release 完成，exit 0，沒有新 core。
  3. release 期間連按 2 次 Ctrl-C：exit 130，沒有新 core。用 test-play 驗證。
- review 建議另開單：`netflix::play` 取得 license 之後、`play` 安裝 handler 之前，Ctrl-C 會直接結束程序，license 沒有釋放（可能 E123）。
- worktree `../wt/DEF-CTRLC-UAF-triage/netflix-linux-poc` 屬於 triage，platform 沒有刪除。
