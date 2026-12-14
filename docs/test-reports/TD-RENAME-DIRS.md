# 測試報告：TD-RENAME-DIRS

- **Issue／PR：** issue #132，PR #133（head `d2df1ee`）
- **Review：** PASS（PR #133 留言）
- **合併 commit：** `ac541f1`（`tools/issue.py merge 133`，父 commit `58e6012`）
- **版號線：** v0.4.0
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-15

## 改動檔案（合併 commit 相對 main）

```
 docs/usage.md    |  32 ++++-
 src/bin/nfpoc.rs |   2 +
 src/lib.rs       |   7 +-
 src/migrate.rs   | 349 +++++++++++++++++++++++++++++++++++++++++++++++
 src/msl.rs       |   8 +-
 src/netflix.rs   |   5 +-
 6 files changed, 388 insertions(+), 15 deletions(-)
```

設定與資料目錄從 `nfplay` 改成 `omniplay`。`nfview` 第 1 次用到路徑時，把舊目錄搬到新位置，並在舊位置留連結。`nfpoc` 只查詢，不搬移。

## 檢查程序

1. 確認主 tree 暫存區是空的，而且沒有進行中的合併。
2. 合併前記錄真的目錄的類型與時間（`stat -c '%n %F %Y'`，不讀內容）。
3. 執行 `tools/issue.py merge 133`。
4. 合併後再記錄 1 次，跑 `migrate` 單元測試。
5. 不執行會用到真的 `HOME` 的 `nfview` 指令（見「注意」）。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 283 passed，1 ignored，0 failed（合併前 273） |
| clippy | `cargo clippy --release --locked --all-targets -- -D warnings`（platform-merge） | exit 0 |
| 合併與 push | `tools/issue.py merge 133` | `MERGED PR #133 (TD-RENAME-DIRS) as ac541f1; pushed main` |
| 驗收條件 1、2 | `cargo test --release --locked --lib migrate` | 10 passed：`migrate_fresh_install`、`migrate_moves_and_links`、`migrate_both_exist_uses_new`、`migrate_second_run_is_quiet`、`migrate_rename_failure_keeps_old`、`migrate_netflix_rename_failure_keeps_old`、`migrate_without_nfview_config`、`migrate_lookup_only_old`、`migrate_lookup_only_new`、`migrate_lookup_none` |
| 驗收條件 3 | 合併前後 `stat -c '%n %F %Y' ~/.config/nfplay ~/.local/share/nfplay ~/.config/omniplay ~/.local/share/omniplay` | 相同。`nfplay` 2 個是 directory，`omniplay` 2 個不存在 |

- 驗收條件 4 的 regress 沒有跑。原因見「注意」。以 PR #133 內文為準（暫時的 `XDG_*`）。

## 注意：真的目錄會在下次執行時搬移

- `migrate::paths()`（`src/migrate.rs:131`）在第 1 次用到設定或資料路徑時搬移舊目錄。`src/lib.rs:43` 的 CDM 路徑也經過它。
- 所以 `ac541f1` 之後 build 的 `nfview`，用真的 `HOME` 執行 `test-play`、`regress.sh`、`browse --fake` 播放等指令時，會把 `~/.config/nfplay` 與 `~/.local/share/nfplay` 搬到 `omniplay`，舊位置留連結。
- 這是設計的行為（REQ-CLI-055）。舊版執行檔（v0.3.0、`nfview-rc`）經連結仍讀得到。
- 主 tree 的 `target/release/nfview` 目前仍是 `a84161e` 的 build，還沒有這段程式。platform 沒有重新 build，等 lead 決定第 1 次搬移的時機。

## 交給 qa

- 驗收用暫時的 `HOME` 與 `XDG_*`。真的目錄第 1 次搬移的時機由 lead 決定。
