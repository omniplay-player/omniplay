# 測試報告：DEF-DSN-MEDIA

- **Issue／PR：** issue #188，PR #192（head `fda0cd4`）
- **Review：** PASS（PR #192 留言）
- **合併 commit：** `2ba4543`（`tools/issue.py merge 192`）
- **版號線：** v0.4.0
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-15

## 改動檔案（合併 commit 相對 main）

```
 src/disney_auth.rs    | 188 ++++++++++++++++++++------------
 src/disney_catalog.rs |  29 ++---
 src/disney_play.rs    | 295 +++++++++++++++++++++++++++++++++++++-------------
 3 files changed, 350 insertions(+), 162 deletions(-)
```

Disney+ 的 `mediaPayload` 本文與 header 改成網頁版的形狀。所有請求的 header 改由共用函式 `disney_auth::request_headers` 產生，`X-Request-Yp-Id` 依登入前與登入後分 2 種值。`OMNIPLAY_DISNEY_DEBUG=1` 時印出錯誤碼與欄位名稱，不印欄位的值。

## 檢查程序

1. 合併經 `tools/lowload.sh --max 99` 取得 `nfperf.lock` 後執行（等待 13 s），再執行 `tools/issue.py merge 192`。
2. base 是 DEF-DSN-DEEPLINK 合併後的 `omniplay`。新版是 platform-merge 的 `omniplay`（`2a669e1`，程式和 `2ba4543` 相同）。
3. 全部在同一次 `tools/lowload.sh --max 4` 內執行。每次用新的暫時 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME`，並設定 `OMNIPLAY_NO_AUDIO=1`。只用 `--fake`、Sintel 與 Axinom 的公開測試內容。沒有送 Netflix 或 Disney+ 的請求。
4. 比對 log 前，去掉時間欄位（`t`、`epoch`、`latency`、`pos`、各種 `ms`）與暫時路徑，再排序。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 428 passed，2 ignored，0 failed（合併前 422）。`omniplay` 執行檔 17 passed（和合併前相同） |
| clippy | `cargo clippy --release --locked --all-targets -- -D warnings`（platform-merge） | exit 0 |
| 合併與 push | `tools/issue.py merge 192` | `MERGED PR #192 (DEF-DSN-MEDIA) as 2ba4543; pushed main` |
| 2 個服務播放 | M3 的只用按鍵腳本（Netflix 20 s、`Esc`、Disney+ 20 s、`Esc`、`Q`），base 與新版 | 2 個都 exit 0。行數 136 對 136。排序後內容相同 |
| 新版的播放 | 同上 | `license released` 2 次，2 次都回到詳細頁。Disney+：`frames: shown=534 dropped=0`，`license 916 bytes` |
| regress | `tools/regress.sh --base <DEF-DSN-DEEPLINK 的結果>` | `summary pass=16 diff=0`，exit 0 |

- 這次的 `load_max=5.07`，`lowload=0`。結果都通過門檻，依決定 79 採用。

## 沒有驗證的項目

- `--fake` 的 Disney+ opener 不送 Disney+ 的請求，所以這次的本文與 header 沒有經過實測。以 `cargo test`（假的 HTTP 回應）與 review 為準。
- 真實帳號的 `mediaPayload`：使用者用 `fda0cd4` 實測中，結果由 lead 補在 issue #188。

## 交給 qa

- 照 issue #188 的驗收條件。
