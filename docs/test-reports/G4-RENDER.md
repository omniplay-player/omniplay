# 測試報告：G4-RENDER

- **分支：** `G4-RENDER`（`512309d`，swe-4）
- **Review：** PASS，見 `handoff/G4-RENDER-review.md`
- **合併 commit：** `1d1424a`（`git merge --no-ff G4-RENDER`，父 commit `29ad693`）
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-14

## 改動檔案

```
 src/bin/nfview/commands/test_subs_render.rs | 161 ++++++++++++++++-
 src/subs.rs                                 |  18 +-
 src/subs/tests.rs                           |  12 ++
 src/subs_render.rs                          | 268 +++++++++++++++++++++++++++-
 tests/fixtures/subs/zh-Hant.vtt             |  60 +++++++
 5 files changed, 511 insertions(+), 8 deletions(-)
```

合併沒有衝突。沒有新增相依套件。

## 檢查程序

1. 執行 `git merge --no-ff --no-commit G4-RENDER`。
2. 執行 `cargo build --release --locked --bins` 與 `cargo test --locked`。
3. 本分支改了 `src/subs.rs`，所以另外跑 G4-SUBS 的 `test-subs en`，確認沒有退步。
4. 都通過後，commit 合併。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins` | exit 0。剩 1 個既有警告 |
| test | `cargo test --locked` | exit 0。lib 32 passed，0 failed（合併前 25 個） |
| G4-SUBS 迴歸 | `./target/release/nfview test-subs en` | exit 0，`cues: 26`，第 1 則與之前相同 |
| 繪製冒煙測試 | — | 沒有執行。`test-subs-render` 會開視窗，platform 不開視窗 |

## 交給 qa

- 依 `handoff/G4-RENDER.md` 的驗收條件實測。一行試播改用主 tree：`./target/release/nfview test-subs-render tests/fixtures/subs/zh-Hant.vtt`。
- review 建議（不擋合併）有 4 項。建議 4 是 CJK 字型的記憶體用量，review 建議改用 mmap 載入字型（做法 A），再用 `tools/measure.sh` 比較 `pss_avg`。要不要做由 lead 決定。
