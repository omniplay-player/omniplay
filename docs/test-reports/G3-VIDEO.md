# 測試報告：G3-VIDEO

- **分支：** `G3-VIDEO`（`8326d0c`，swe-2，第 2 輪）
- **Review：** 第 2 輪 PASS，見 `handoff/G3-VIDEO-review.md` 的「第 2 輪 Reply」
- **合併 commit：** `73d150d`（`git merge --no-ff G3-VIDEO`，父 commit `2f714b1`）
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-14

## 改動檔案

```
 Cargo.lock                            | 2513 +++++++++++++++++++++++++++++++--
 Cargo.toml                            |    1 +
 src/bin/nfview/commands/test_video.rs |  303 +++-
 src/video_out.rs                      |  212 +++
 4 files changed, 2915 insertions(+), 114 deletions(-)
```

合併沒有衝突。新增相依套件：`eframe = 0.38.0`（features：default_fonts、wayland、wgpu、x11）。`Cargo.lock` 的增量來自 eframe 與 wgpu 的相依。

## 檢查程序

1. 執行 `git merge --no-ff --no-commit G3-VIDEO`。
2. 執行 `cargo build --release --locked --bins` 與 `cargo test --locked`。加 `--locked` 是為了確認 `Cargo.lock` 與 `tools/release.py` 的出版 build 一致。
3. 兩項都通過後，commit 合併。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins` | exit 0，50.27 秒。剩 1 個既有警告 |
| test | `cargo test --locked` | exit 0。lib 25 passed，0 failed。本分支沒有新增單元測試 |
| 冒煙測試 | — | 沒有執行。`nfview test-video` 會開視窗，platform 不開視窗 |

## 交給 qa

- 依 `handoff/G3-VIDEO.md` 的驗收條件實測。一行試播改用主 tree：`./target/release/nfview test-video 60`。
- review 建議（不擋合併）：
  - `test_video.rs:91`：`Cdm::load` 失敗時的錯誤訊息沒有 `decoder error:` 前綴。
  - `test_video.rs:102`：`testcontent::license` 沒有逾時。網路停住時關窗，join 會一直等。
- license 失敗時的 SIGSEGV（rc=139）由 DEF-CDM-EARLY-DESTROY 處理。
