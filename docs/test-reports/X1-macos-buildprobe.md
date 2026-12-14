# 測試報告：X1-macos-buildprobe

- **Issue／PR：** issue #118，PR #119（head `2e17acd`）
- **Review：** PASS（PR #119 留言）
- **合併 commit：** `633c814`（`tools/issue.py merge 119 --force`，父 commit `079829d`）
- **版號線：** 不屬於任何版本（lead 決定 69 補充 2，研究任務用 `--force` 合併）
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-14

## 改動檔案（合併 commit 相對 main）

```
docs/platforms/macos/research.md     | 154 ++++++++++++++++++++++++++++++++++-
 tools/macos/.gitignore               |   2 +
 tools/macos/build-probe.sh           |  84 +++++++++++++++++++
 tools/macos/probe/.cargo/config.toml |   9 ++
 tools/macos/probe/Cargo.lock         |  60 ++++++++++++++
 tools/macos/probe/Cargo.toml         |  15 ++++
 tools/macos/probe/src/main.rs        |  18 ++++
 7 files changed, 338 insertions(+), 4 deletions(-)
```

研究文件與 macOS 建置探測腳本（`tools/macos/`，不在 build 與 release 範圍）。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 265 passed，1 ignored，0 failed |
| clippy | `cargo clippy --release --locked --all-targets -- -D warnings`（platform-merge） | exit 0 |
| 合併與 push | `tools/issue.py merge 119 --force` | `MERGED PR #119 (X1-macos-buildprobe) as 633c814; pushed main` |
| 文件 | `sttc_lint docs/platforms/macos/research.md` | `0 finding(s)` |
| 一行試播 | `tools/macos/build-probe.sh` | exit 0，`build-probe: done: tools/macos/out/Probe.app`。lead 決定 65 補充 2：結束碼 0 就是通過，不用 `rcodesign verify` 判定 |

## 交給 qa

- qa 只驗證建置腳本：`tools/macos/build-probe.sh` 結束碼 0。使用者沒有 Mac，`.app` 的啟動測試無限延期。
