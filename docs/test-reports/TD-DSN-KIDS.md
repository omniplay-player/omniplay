# 測試報告：TD-DSN-KIDS

- **Issue／PR：** issue #207，PR #216（head `e2945f2`）
- **Review：** PASS（issue #207 lead 留言）
- **合併 commit：** `c451297`（`tools/issue.py merge 216`）
- **版號線：** v0.4.0
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-16

## 改動檔案（合併 commit 相對 main）

```
 src/disney_catalog.rs                       | 279 +++++++++++++++++++++++++---
 tests/fixtures/disney/README.md             |   2 +
 tests/fixtures/disney/profile_me_adult.json |  13 ++
 tests/fixtures/disney/profile_me_kids.json  |  13 ++
 4 files changed, 282 insertions(+), 25 deletions(-)
```

Disney+ 的目錄請求依目前的設定檔帶 `kidsModeEnabled` 與 `impliedMaturityRating`。回應沒有分級時用 1850。切換設定檔後，下一個請求用新設定檔的值。

## 檢查程序

1. 合併經 `tools/lowload.sh --max 99 --hold 1` 取得 `nfperf.lock` 後執行（等待 1 s），再執行 `tools/issue.py merge 216`。合併前確認 PR head 是 `e2945f2`。
2. base 是 DEF-DSN-MULTIMAP 合併後的 `omniplay`（`3f21231`）。之後 main 只改 `tools/` 與文件，程式相同。新版是 platform-merge 的 `omniplay`（`1d3a16b`，程式和 `c451297` 相同）。
3. 每次用新的暫時 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME`，並設定 `OMNIPLAY_NO_AUDIO=1`。只用 `--fake`、Sintel 與 Axinom 的公開測試內容。沒有送 Netflix 或 Disney+ 的請求。
4. 用拿掉 `profiles.json` 的假目錄，以免設定檔選單改變按鍵腳本的結果。
5. 比對 log 前，去掉時間欄位（`t`、`epoch`、`latency`、`pos`、各種 `ms`）與暫時路徑，再排序。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 514 passed，3 ignored，0 failed（合併前 510）。`omniplay` 執行檔 17 passed（和合併前相同） |
| clippy | `cargo clippy --release --locked --all-targets -- -D warnings`（platform-merge） | exit 0 |
| 合併與 push | `tools/issue.py merge 216` | `MERGED PR #216 (TD-DSN-KIDS) as c451297; pushed main` |
| `browse --fake` | M3 的只用按鍵腳本（Netflix 20 s、`Esc`、Disney+ 20 s、`Esc`、`Q`），base 與新版 | 2 個都 exit 0。行數 292 對 292。`license released` 都是 2 次。排序後只有時間、畫格數與海報載入數的差異 |
| 簽章與 token | `rg -c 'hmac=\|psid=\|aid=\|did=\|eyJ\|Bearer [A-Za-z0-9]'`，搜尋 log 與暫時目錄 | base 與新版都是 0 個檔案 |
| 設定檔 id 與名稱 | `rg -c 'FAKEPRF-\|Fake Kid\|Fake Adult\|Fake Locked'`，搜尋 log | base 與新版都是 0 筆 |
| regress | `tools/regress.sh --base <DEF-DSN-MULTIMAP 的結果>` | `summary pass=16 diff=0`，exit 0 |

- 這次的 `load_max=29.74`（合併）與 `31.63`（實測），本機有不屬於本專案的負載。結果都通過門檻，依決定 79 採用。

## 沒有驗證的項目

- `kidsModeEnabled` 與 `impliedMaturityRating` 的值、切換後的網址、更新失敗時的處理：`--fake` 的目錄不送這個請求。以 `cargo test`（2 個新的 fixture）與 review 為準。
- 真實帳號的兒童設定檔：qa 實測。要用帳號時先向 lead 申請租約。

## 交給 qa

- 照 issue #207 的驗收條件。
- 使用者另外用 `~/.local/bin/omniplay-dev`（`c451297`）自己試看 Disney+，這個版本含本任務。
