# 測試報告：G4-FONTMEM

- **分支：** `G4-FONTMEM`（`ddbec33`，swe-6）
- **Review：** PASS，見 `handoff/G4-FONTMEM-review.md`
- **合併 commit：** `68f8682`（`git merge --no-ff G4-FONTMEM`，父 commit `00b02bc`）
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-14

## 改動檔案

```
 src/bin/nfview/commands/test_subs_render.rs |  10 ++-
 src/subs_render.rs                          | 100 ++++++++++++++++++++++++++--
 2 files changed, 102 insertions(+), 8 deletions(-)
```

合併沒有衝突。沒有新增相依套件（mmap 用既有的 `libc`）。

## 檢查程序

1. 執行 `git merge --no-ff --no-commit G4-FONTMEM`。
2. 執行 `cargo build --release --locked --bins` 與 `cargo test --locked`。
3. 兩項都通過後，commit 合併。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins` | exit 0。剩 1 個既有警告 |
| test | `cargo test --locked` | exit 0。lib 35 passed，0 failed（合併前 32 個） |
| PSS 量測與繪製冒煙測試 | — | 沒有執行。`test-subs-render` 會開視窗，platform 不開視窗 |

PSS 改前改後的數字見 `handoff/G4-FONTMEM.md` 的 Reply 區（swe-6 量測）。

## 交給 qa

- 依 `handoff/G4-FONTMEM.md` 的驗收條件實測。一行試播改用主 tree：`./target/release/nfview test-subs-render tests/fixtures/subs/zh-Hant.vtt`。
- 驗收條件 1 的 PSS 比較：用主 tree 執行檔，播放中執行 `tools/measure.sh '^\./target/release/nfview test-subs-render' 30`。改後的 `pss_avg` 要比改前至少少 25 MiB。
- review 建議（不擋合併）共 4 項，都是註解、錯誤訊息與測試指令極端參數。見 review 單。
