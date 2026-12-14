# 測試報告：DEF-RELEASE-LOG

- **Issue／PR：** issue #83，PR #84（head `da9add6`）
- **Review：** 第 3 次 PASS（PR #84 留言）
- **合併 commit：** `b0b1b91`（`tools/issue.py merge 84`，父 commit `588a556`）
- **版號線：** v0.4.0（排在 TD-MULTISRC #125 之前）
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-15

## 改動檔案（合併 commit 相對 main）

```
 src/browse.rs      | 162 +++++++++++++++++++++++++++++++++++++++++++++++------
 src/engine.rs      |   4 +-
 src/netflix.rs     |  32 ++++++-----
 src/nfsource.rs    |   9 ++-
 src/testcontent.rs |   3 +-
 5 files changed, 176 insertions(+), 34 deletions(-)
```

browse 的 `play end` 行依 license 狀態寫 `license released`、`no license` 或 `license release failed`。

## 檢查程序

1. 確認主 tree 暫存區是空的，而且沒有進行中的合併。
2. 執行 `tools/issue.py merge 84`。
3. 主 tree 的 `nfperf.lock` 當時有量測在用（G6-SEEK-FIX2 的 lowload），所以沒有重新 build 主 tree 的執行檔。改用 `../wt/platform-merge` 的執行檔。它是 `issue.py merge` 剛 build 的，程式碼和 `b0b1b91` 相同（差異只有 `docs/releases/next.md`、`handoff/KICKOFF-pm.md`、`tasks/backlog.md`）。
4. 3 種情況都經主 tree 的 `tools/headless.sh` 執行，不連 Netflix。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 279 passed，1 ignored，0 failed |
| clippy | `cargo clippy --release --locked --all-targets -- -D warnings`（platform-merge） | exit 0 |
| 合併與 push | `tools/issue.py merge 84` | `MERGED PR #84 (DEF-RELEASE-LOG) as b0b1b91; pushed main` |
| 驗收條件 1、4（有 license） | `NFVIEW_UI_SCRIPT="2:key=enter;4:key=enter;12:key=q;15:key=q" headless.sh <nfview> browse --fake tests/fixtures/browse` | exit 0。`play end id=95034000 via=Q license released report_ms=0 release_ms=9` |
| 驗收條件 2、4（E123） | `NFVIEW_FAKE_E123=1 NFVIEW_UI_SCRIPT="2:key=enter;4:key=enter;8:key=escape;10:key=q"`，同上 | exit 0。`play end id=95034000 via=Esc no license report_ms=0 release_ms=1` |
| 驗收條件 2、4（準備播放時 Ctrl-C） | `browse --fake tests/fixtures/browse --fake-delay-ms 0`，`NFVIEW_UI_SCRIPT="2:key=Enter;3:key=Enter"`，`play prepare` 後 0.2 s、0.4 s 各送 1 次 SIGINT | exit 130。`play end id=95034000 via=cancel no license report_ms=0 release_ms=8` |
| 驗收條件 3 | `cargo test --release --locked --lib browse` | `play_end_license_wording`、`license_log_states` 通過 |
| 驗收條件 5 | `rg -n 'play end' docs/workflow/measure.md docs/usage.md` | 0 筆，不需要改文件 |
| core dump | `coredumpctl list --since -10min` | 沒有項目 |

- 對照：DEF-BROWSE-CTRLC 合併時，同樣的 Ctrl-C 情況寫 `via=cancel license released`。現在是 `no license`。

## 交給 qa

- 用主 tree 的執行檔跑上表 3 種情況（主 tree 重新 build 之後）。不需要播 Netflix。
