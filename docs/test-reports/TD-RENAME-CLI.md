# 測試報告：TD-RENAME-CLI

- **Issue／PR：** issue #123，PR #124（head `78e84fc`）
- **Review：** PASS（PR #124 留言）
- **合併 commit：** `8159581`（`tools/issue.py merge 124`，父 commit `42feb5e`）
- **版號線：** v0.4.0（排在 TD-MULTISRC #122 之前）
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-14

## 改動檔案（合併 commit 相對 main）

```
 docs/usage.md, src/bin/omniplay/commands/{login,mod,play,test_play,test_seek}.rs,
 src/bin/omniplay/main.rs, src/browse.rs, src/lib.rs, src/subs_render.rs, src/userenv.rs
 11 files changed, 318 insertions(+), 78 deletions(-)
```

## 檢查程序

1. 確認主 tree 暫存區是空的，而且沒有進行中的合併。
2. 執行 `tools/issue.py merge 124`。
3. 在主 tree 重新 build，跑驗收條件 1～5。不連 Netflix。
4. `login` 的測試把 `HOME` 與 `XDG_CONFIG_HOME` 指到 scratchpad。真實的登入資料檔只比對 `stat -c '%Y %s'`，不讀內容。
5. 輸入欄位要終端機，所以用 `script -qec` 提供 pty，送 3 次 Enter。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 270 passed，1 ignored；nfview bin 4 passed；0 failed（合併前 lib 265） |
| clippy | `cargo clippy --release --locked --all-targets -- -D warnings`（platform-merge） | exit 0 |
| 合併與 push | `tools/issue.py merge 124` | `MERGED PR #124 (TD-RENAME-CLI) as 8159581; pushed main` |
| 驗收條件 1 | `nfview login` | exit 2，stderr `usage: nfview login <service>; services: netflix` |
| 驗收條件 1 | `nfview login abc` | exit 2，stderr `unknown service: abc` 與同一行 usage |
| 驗收條件 1 | `nfview login netflix`，3 個欄位都按 Enter | exit 1，`Error: NetflixId and SecureNetflixId are required`。scratchpad 沒有產生檔案。真實登入資料檔的 `stat` 前後相同 |
| 驗收條件 2 | `nfview --help` | 2 段：使用者指令（不帶指令、`browse`、`login`、`play`）與「開發用」 |
| 驗收條件 2 | `NFVIEW_UI_SCRIPT=3:key=q tools/headless.sh ./target/release/nfview --fake tests/fixtures/browse` | exit 0，`page=home ready ms=504` |
| 驗收條件 2 | 同上，`browse --fake tests/fixtures/browse` | exit 0，`page=home ready ms=505` |
| 驗收條件 3 | `nfview play https://example.com/x` | exit 2，stderr 1 行：`無法播放：不認得的網址或 id：https://example.com/x。…` |
| 驗收條件 4 | `cargo test --release --locked --lib userenv` | 5 passed：`new_name_only`、`old_name_only`、`both_set_new_wins`、`none_set`、`empty_is_not_set` |
| 驗收條件 5 | `tools/lowload.sh --max 4 --wait 900 -- tools/regress.sh --out now.txt --base <v0.3.0-rc.1 的結果>` | exit 0，`summary pass=16 diff=0`，`lowload=1`（load 3.25～3.54，等了 632 秒） |
| core dump | `coredumpctl list --since -10min` | 沒有項目 |

## 沒有驗證的項目

- `nfview` 不帶參數、不帶 `--fake`：會用真實帳號開選片畫面，platform 不執行。驗收條件 2 寫明用 `--fake` 的 fixture，已用 `nfview --fake` 驗證。
- 驗收條件 3 的 5 個網址案例與驗收條件 4 的截圖驗收：platform 沒有逐項重跑，以 PR #124 內文為準。nfview bin 的 4 個測試通過。

## 交給 qa

- 環境變數改名：新名稱與舊名稱都可以用，兩個都設時用新的。
