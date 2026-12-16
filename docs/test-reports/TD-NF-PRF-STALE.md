# 測試報告：TD-NF-PRF-STALE

- **Issue／PR：** issue #217，PR #218（head `f1b5a07`）
- **Review：** PASS（issue #217 lead 留言）
- **合併 commit：** `e4efff9`（`tools/issue.py merge 218`）
- **版號線：** v0.4.0
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-16

## 改動檔案（合併 commit 相對 main）

```
 src/catalog.rs | 149 ++++++++++++++++++++++++++++++++++++++++++++++++++++++++-
 1 file changed, 148 insertions(+), 1 deletion(-)
```

切換設定檔時，`refresh_site()` 成功後再呼叫 1 次 `clear_profile_data()`。空窗中開始的抓取結果不進快取，browse 再抓 1 次。

## 檢查程序

1. 合併前確認 PR head 是 `f1b5a07`。
2. 合併經 `tools/lowload.sh --max 99 --hold 1` 取得 `nfperf.lock` 後執行（等待 1 s），再執行 `tools/issue.py merge 218`。
3. base 是 TD-DSN-KIDS 合併後的 `omniplay`（`c451297`）。之後 main 只改 `tools/` 與文件，程式相同。新版是 platform-merge 的 `omniplay`（`86a13db`，程式和 `e4efff9` 相同）。
4. 每次用新的暫時 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME`，並設定 `OMNIPLAY_NO_AUDIO=1`。只用 `--fake`、Sintel 與 Axinom 的公開測試內容。沒有送 Netflix 或 Disney+ 的請求。
5. 比對 log 前，去掉時間欄位（`t`、`epoch`、`latency`、`pos`、各種 `ms`）與暫時路徑，再排序。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 520 passed，3 ignored，0 failed（合併前 514）。`omniplay` 執行檔 17 passed（和合併前相同） |
| clippy | `cargo clippy --release --locked --all-targets -- -D warnings`（platform-merge） | exit 0 |
| 合併與 push | `tools/issue.py merge 218` | `MERGED PR #218 (TD-NF-PRF-STALE) as e4efff9; pushed main` |
| `browse --fake`（拿掉 `profiles.json`） | M3 的只用按鍵腳本，base 與新版 | 2 個都 exit 0。行數 292 對 292。`license released` 都是 2 次。排序後只有時間、畫格數與海報載入數的差異 |
| 設定檔選單與切換（只用按鍵） | 選單選 #2、重開、`P` 切到兒童設定檔 | 3 次都 exit 0。重開時記住 #2，切換後 `services.json` 的 `profile` 改成兒童設定檔的 id，權限 600 |
| 設定檔 id、PIN、名稱 | 搜尋 log、設定與快取目錄 | 0 筆。快取路徑沒有明文 id |
| regress | `tools/regress.sh --base <TD-DSN-KIDS 的結果>` | `summary pass=16 diff=0`，exit 0 |

- 這次的 `load_max=18.06`（合併）與 `26.97`（實測），本機有不屬於本專案的負載。結果都通過門檻，依決定 79 採用。

## 沒有驗證的項目

- 切換空窗中開始的抓取：`--fake` 的時間無法控制，以 `cargo test`（假的 HTTP 回應讓 `fetch_site` 等待）與 review 為準。
- 真實帳號的切換：qa 實測。要用帳號時先向 lead 申請租約。

## 交給 qa

- 照 issue #217 的驗收條件。
- 切換設定檔後，browse 可能多抓 1 次目錄。這是預期的行為。
