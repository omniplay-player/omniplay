# 測試報告：D1-PROFILE

- **Issue／PR：** issue #203，PR #206（head `decc13b`）
- **Review：** PASS（PR #206 留言）
- **合併 commit：** `b27f7df`（`tools/issue.py merge 206`）
- **版號線：** v0.4.0
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-15

## 改動檔案（合併 commit 相對 main）

```
 src/bin/omniplay/commands/browse.rs                |  51 +-
 src/disney_auth.rs                                 | 130 ++++-
 src/disney_catalog.rs                              | 543 ++++++++++++++++++++-
 tests/fixtures/disney/（5 個檔）
 8 files changed, 703 insertions(+), 47 deletions(-)
```

Disney+ 設定檔的清單、切換與 PIN。切換成功後，登入資料檔的 token 換成新值，目錄快取清除。

## 檢查程序

1. 合併經 `tools/lowload.sh --max 99` 取得 `nfperf.lock` 後執行（等待 1256 s），再執行 `tools/issue.py merge 206`。
2. base 是 M2 合併後的 `omniplay`。新版是 platform-merge 的 `omniplay`（`c91048b`，程式和 `b27f7df` 相同）。
3. 全部在同一次 `tools/lowload.sh --max 4` 內執行。每次用新的暫時 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME`，並設定 `OMNIPLAY_NO_AUDIO=1`。只用 `--fake`、Sintel 與 Axinom 的公開測試內容。沒有送 Netflix 或 Disney+ 的請求。
4. 比對 log 前，去掉時間欄位（`t`、`epoch`、`latency`、`pos`、各種 `ms`）與暫時路徑，再排序。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 472 passed，2 ignored，0 failed（合併前 461）。`omniplay` 執行檔 17 passed（和合併前相同） |
| clippy | `cargo clippy --release --locked --all-targets -- -D warnings`（platform-merge） | exit 0 |
| 合併與 push | `tools/issue.py merge 206` | `MERGED PR #206 (D1-PROFILE) as b27f7df; pushed main` |
| 條件 4：`browse --fake` | M3 的只用按鍵腳本（Netflix 20 s、`Esc`、Disney+ 20 s、`Esc`、`Q`），base 與新版 | 2 個都 exit 0。行數 136 對 136。排序後只差 1 行：`posters loading visible=13` 的 `loading=13` 對 `loading=10`（海報載入的時間差）。`license released` 2 次 |
| 條件 4：regress | `tools/regress.sh --base <M2 的結果>` | `summary pass=16 diff=0`，exit 0 |
| 條件 2：PIN 與 token | `rg -cF` 測試的假 PIN（2 個）、假 token（`FAKE-SWITCH`）、假設定檔 id（`FAKEPRF-D`），範圍是合併的 build／test log 與上方的 log | 4 個都是 0 筆 |

- 這次的 `load_max=6.60`，`lowload=0`。結果都通過門檻，依決定 79 採用。

## 沒有驗證的項目

- 條件 1（欄位對應、切換後的 token 與快取、PIN 錯誤、401 後重送、`entryPin`）與條件 3：以 `cargo test`（假的 HTTP 回應）、PR 內文與 review 為準。
- 真實帳號的設定檔切換（REQ-PRF-020）：qa 用 Disney+ 租約實測。

## 交給 qa

- 照 issue #203 的驗收條件。
- 這個 PR 先合併。PR #204 合併時處理 `gql_yp` 的衝突（`switchProfile` 的 429 也要回 `Http 429`），並接上 M5 的 `set_profile_id()`（lead）。
