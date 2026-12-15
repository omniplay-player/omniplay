# 測試報告：D1-LOGIN

- **Issue／PR：** issue #139，PR #152（head `72a8bbd`）
- **Review：** PASS（PR #152 留言）
- **合併 commit：** `9be20de`（`tools/issue.py merge 152`）
- **版號線：** v0.4.0
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-15

## 改動檔案（合併 commit 相對 main）

```
 docs/usage.md                      |   29 +-
 src/bin/omniplay/commands/login.rs |   11 +-
 src/disney_auth.rs                 | 1098 ++++++++++++++++++++++++++++++++++++
 src/lib.rs                         |    1 +
 src/userenv.rs                     |    6 +
 5 files changed, 1143 insertions(+), 2 deletions(-)
```

新增 `omniplay login disney`。

## 檢查程序

1. 合併經 `tools/lowload.sh --max 99` 取得 `nfperf.lock` 後執行，再執行 `tools/issue.py merge 152`。
2. 實測用 `../wt/platform-merge` 的 `omniplay`（`e9fc001`）。它和 `9be20de` 的程式相同。
3. 全部經 `tools/lowload.sh --max 4` 執行。每次用新的暫時 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME`。
4. 沒有執行真實的 `omniplay login disney`（lead 指示，決定 59）。
5. regress 的 base 是 TD-UI-PLAYER-SPLIT 合併後（`41bcc65`）的結果檔。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 334 passed，2 ignored，0 failed（合併前 319 passed，1 ignored） |
| clippy | `cargo clippy --release --locked --all-targets -- -D warnings`（platform-merge） | exit 0 |
| 合併與 push | `tools/issue.py merge 152` | `MERGED PR #152 (D1-LOGIN) as 9be20de; pushed main` |
| help | `omniplay --help` | exit 0 |
| 不存在的服務 | `omniplay login bogus` | exit 2。stderr：`unknown service: bogus`、`usage: omniplay login <service>; services: netflix, disney` |
| regress | `tools/regress.sh --base <41bcc65 的結果>` | `summary pass=16 diff=0`，exit 0。`lowload=1`，`load_max=3.14` |

- regress 第 1 次和 help 等項目一起跑，`load_max=4.05`，`lowload=0`，不採用。上表是單獨重跑的結果。
- 暫時 `HOME` 內只有 `.config/pulse/cookie`（PulseAudio 自己建立）。沒有 omniplay 的登入資料檔。

## 發現的問題

- `omniplay --help` 的 `login` 行仍寫 `login <service>  log in (services: netflix)`，沒有 `disney`。位置是 `src/bin/omniplay/commands/mod.rs:23`，不在本任務的 Scope 內。交 lead 決定由哪個任務修改。

## 交給 qa

- 照 issue #139 的驗收條件。
- 真實帳號的登入由 lead 開 pane，使用者自己輸入（決定 59）。
