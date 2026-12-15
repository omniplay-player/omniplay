# 測試報告：D1-CATALOG

- **Issue／PR：** issue #146，PR #147（head `102d5e2`）
- **Review：** 第 3 輪 PASS（PR #147 留言）
- **合併 commit：** `3f897cb`（`tools/issue.py merge 147`）
- **版號線：** v0.4.0
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-15

## 改動檔案（合併 commit 相對 main）

```
 src/browse.rs         | 145 ++++----
 src/catalog.rs        |  66 ++--
 src/disney_catalog.rs | 890 ++++++++++++++++++++++++++++++++++++++++++++++++++
 src/lib.rs            |   1 +
 tests/fixtures/disney/（15 個檔）
 19 files changed, 2293 insertions(+), 93 deletions(-)
```

新增 Disney+ 的目錄來源（首頁、詳細頁、季與集、搜尋、繼續觀看）。`catalog.rs` 的 `id` 從 `u64` 改成 `String`（N2）。

## 檢查程序

1. 第 1 次合併（第 2 輪 head）build 失敗：UX-BAR 新增的 `src/browse.rs:1114` 傳 `String` 給要 `&str` 的 `key()`。swe-87 merge main 並修正後，第 3 輪 review PASS。
2. 合併前，把 DEF-DSN-LOGIN2 合併後（`1cec9b8`）的 `omniplay` 當作 base。
3. 合併經 `tools/lowload.sh --max 99` 取得 `nfperf.lock` 後執行，再執行 `tools/issue.py merge 147`。
4. 合併後，把 platform-merge 的 `omniplay`（`a08b906`，程式和 `3f897cb` 相同）複製出來實測。
5. 經 `tools/lowload.sh --max 4` 執行。每次用新的暫時 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME`。只用 `--fake` 與 Sintel，沒有對 Disney+ 送出請求。
6. 比對 log 前，去掉時間欄位（`t`、`epoch`、`latency`、`pos`、各種 `ms`）與暫時路徑。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 395 passed，2 ignored，0 failed（合併前 377） |
| clippy | `cargo clippy --release --locked --all-targets -- -D warnings`（platform-merge） | exit 0 |
| 合併與 push | `tools/issue.py merge 147` | `MERGED PR #147 (D1-CATALOG) as 3f897cb; pushed main` |
| 條件 5：`browse --fake` | 首頁、詳細頁、播第 1 集、`Esc`、`Esc`、搜尋 `sintel`、`Esc`、`Q`。base 與新版同一個腳本 | 2 個都 exit 0。`[ui]`、`[browse]` 行 60 對 60。只有 1 行不同：`seek done` 的 `sync_p95_2s`（0.6ms 對 1.8ms），這是同步誤差，和時間有關 |
| 條件 5：regress | `tools/regress.sh --base <1cec9b8 的結果>` | `summary pass=16 diff=0`，exit 0。`lowload=0`，`load_max=4.95`（決定 79） |

- `browse --fake` 與 regress 同一次執行，`lowload=0`，`load_max=4.95`。原因是本機有 3 個不屬於本專案的 `qemu-system-x86`。結果通過門檻，依決定 79 採用。

## 沒有驗證的項目

- 換季：腳本沒有換季的操作。以 PR 內文為準。
- 條件 1～4（7 個 `Source` 函式、海報網址不含 token、User-Agent、log 不含 token）：以 `cargo test`（395 passed）與 review 為準。
- review 第 1 輪的 N2（重複的 getPage）、N4（rank）：lead 決定由 M3 處理。

## 交給 qa

- 照 issue #146 的驗收條件（REQ-DSN-040）。
- 真實帳號的 T9 實測：等 Disney+ 登入（#156）成功後，lead 安排 qa。
