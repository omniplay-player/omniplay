# 測試報告：TD-DSN-PLAY-NITS

- **Issue／PR：** issue #189，PR #204（head `3730f1f`）
- **Review：** PASS（issue #189 lead 留言）
- **合併 commit：** `3a6314d`（`tools/issue.py merge 204`）
- **版號線：** v0.4.0
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-16

## 改動檔案（合併 commit 相對 main）

```
 src/bin/omniplay/commands/browse.rs      |  13 ++
 src/bin/omniplay/commands/disney_open.rs |  40 +++++-
 src/bin/omniplay/commands/play.rs        |   5 +
 src/disney_auth.rs                       | 121 +++++++++++++-----
 src/disney_play.rs                       | 206 ++++++++++++++++++++++++++++---
 5 files changed, 331 insertions(+), 54 deletions(-)
```

Disney+ 的 HTTP 429 判「服務暫時無法使用」，不判登入失效（含 `switchProfile`）。結束事件在 release 時只排入佇列，等待移到畫面關閉之後。

## 檢查程序

1. 合併經 `tools/lowload.sh --max 99` 取得 `nfperf.lock` 後執行（等待 1 s），再執行 `tools/issue.py merge 204`。D1-PROFILE 先合併，`gql_yp` 的衝突由這個 PR 解好（swe 的 `3730f1f`）。
2. base 是 P2 合併後的 `omniplay`。新版是 platform-merge 的 `omniplay`（`3a9f902`，程式和 `3a6314d` 相同）。
3. 和 P2 的檢查在同一次 `tools/lowload.sh --max 99 --hold 1` 內執行。每次用新的暫時 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME`，並設定 `OMNIPLAY_NO_AUDIO=1`。只用 `--fake`、Sintel 與 Axinom 的公開測試內容。沒有送 Netflix 或 Disney+ 的請求。
4. 用拿掉 `profiles.json` 的假目錄，以免設定檔選單改變按鍵腳本的結果。
5. 比對 log 前，去掉時間欄位（`t`、`epoch`、`latency`、`pos`、各種 `ms`）與暫時路徑，再排序。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 493 passed，2 ignored，0 failed（合併前 489）。`omniplay` 執行檔 17 passed（和合併前相同） |
| clippy | `cargo clippy --release --locked --all-targets -- -D warnings`（platform-merge） | exit 0 |
| 合併與 push | `tools/issue.py merge 204` | `MERGED PR #204 (TD-DSN-PLAY-NITS) as 3a6314d; pushed main` |
| `browse --fake` | M3 的只用按鍵腳本（Netflix 20 s、`Esc`、Disney+ 20 s、`Esc`、`Q`），base 與新版 | 2 個都 exit 0。行數 138 對 138，排序後內容相同。`license released` 2 次 |
| regress | `tools/regress.sh --base <P2 的結果>` | `summary pass=16 diff=0`，exit 0 |

- 這次的 `load_max=20.77`，本機有不屬於本專案的負載。結果都通過門檻，依決定 79 採用。

## 沒有驗證的項目

- 429 的分類、結束事件的排入與等待（`NFVIEW_FAKE_PROGRESS_DELAY_MS`）：以 `cargo test`、PR 內文與 review 為準。
- 真實帳號的 Disney+ 播放：lead 安排 qa。

## 交給 qa

- 照 issue #189 的驗收條件。
- log 的順序改了：`license released`、CDM 結束、畫面關閉之後，才出現 `[disney] progress playbackEnded sent`。比對時用新的順序。
