# 測試報告：DEF-CDM-EARLY-DESTROY

- **分支：** `DEF-CDM-EARLY-DESTROY`（`210675a` 修正、`8c22a05` 迴歸測試，triage）
- **Review：** PASS，見 `handoff/DEF-CDM-EARLY-DESTROY-review.md`
- **合併 commit：** `995d6d0`（`git merge --no-ff DEF-CDM-EARLY-DESTROY`，父 commit `ec56866`）
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-14

## 改動檔案

```
 examples/early_destroy.rs | 78 +++++++++++++++++++++++++++++++++++++++++++++++
 src/cdm.rs                | 33 +++++++++++++++++---
 2 files changed, 106 insertions(+), 5 deletions(-)
```

合併沒有衝突。review 要求確認 `examples/early_destroy.rs` 已經 commit 到分支：已確認，在 `8c22a05`。

## 檢查程序

1. 執行 `git merge --no-ff --no-commit DEF-CDM-EARLY-DESTROY`。
2. 執行 `cargo build --release --locked --bins --example early_destroy` 與 `cargo test --locked`。
3. 執行迴歸測試與冒煙測試，比對執行前後的 core dump 數。
4. 都通過後，commit 合併。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins --example early_destroy` | exit 0。剩 1 個既有警告 |
| test | `cargo test --locked` | exit 0。lib 25 passed，0 failed |
| 迴歸（驗收條件 1） | `NOWAIT=1 ./target/release/examples/early_destroy load`，5 次 | `0 0 0 0 0` |
| 迴歸（驗收條件 1） | `NOWAIT=1 ./target/release/examples/early_destroy challenge`，5 次 | `0 0 0 0 0` |
| 冒煙（驗收條件 3） | `nfplay test-play vo=null ao=null length=2`，2 次 | `0 0` |
| 冒煙（驗收條件 3） | `NFPLAY_CDM_DECODE=1 nfplay test-play vo=null ao=null length=2` | `0` |
| core dump | `coredumpctl list --no-legend \| wc -l`（所有程序） | 測試前後都是 32，沒有新項目 |

`NOWAIT=1` 讓程序在最後一次 drop 後立刻結束，這是最容易觸發崩潰的時序。

## 交給 qa

- 驗收條件 2 要 G3-VIDEO 的視窗，platform 沒有執行。G3-VIDEO 已在 `73d150d` 合併，可以直接驗證：
  1. 把 `testcontent::LICENSE_URL` 暫時改壞（只在 qa 自己的 build，不 commit）。
  2. 執行 `nfview test-video` 3 次。
  3. 預期 `rc=1`，印出 `decoder error`，不是 139。
- review 建議（不擋合併）：`src/cdm.rs:134` 用字串比對路徑；`src/cdm.rs:124-128` 註解補上剩餘風險。
- worktree 屬於 triage，platform 沒有刪除。
