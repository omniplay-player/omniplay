# 測試報告：DEF-DSN-MULTIMAP

- **Issue／PR：** issue #210，PR #211（head `b1c127a`）
- **Review：** 第 2 輪獨立複審 PASS（issue #210 lead 留言），2 項退修都已解決
- **合併 commit：** `3f21231`（`tools/issue.py merge 211`，沒有用 `--force`）
- **版號線：** v0.4.0
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-16

## 改動檔案（合併 commit 相對 main）

```
 src/engine.rs                               | 680 +++++++++++++++++++++++++---
 src/hls.rs                                  |  74 ++-
 src/hls/tests.rs                            | 114 +++++
 src/seek_index.rs                           |  54 ++-
 tests/fixtures/hls/multimap-aba.m3u8        |  18 +
 tests/fixtures/hls/multimap-clear-cenc.m3u8 |  17 +
 tests/fixtures/hls/multimap-ts.m3u8         |  10 +
 7 files changed, 880 insertions(+), 87 deletions(-)
```

HLS media playlist 可以有多個 `EXT-X-MAP`。engine 依 map 分段，換 init segment 時重新設定。log 與錯誤中的網址遮罩簽章參數。格式判斷用原始網址去掉查詢與片段後的路徑。

## 檢查程序

1. PATROL-LEAD（PR #213）合併後才開始，2 個合併依序執行。
2. 合併經 `tools/lowload.sh --max 99 --hold 1` 取得 `nfperf.lock` 後執行（等待 47 s），再執行 `tools/issue.py merge 211`。
3. base 是 TD-DSN-PLAY-NITS 合併後的 `omniplay`（`3a6314d`）。之後 main 只改 `tools/`，程式相同。新版是 platform-merge 的 `omniplay`（`8b5f7e8`，程式和 `3f21231` 相同）。
4. 每次用新的暫時 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME`，並設定 `OMNIPLAY_NO_AUDIO=1`。只用 `--fake`、Sintel 與 Axinom 的公開測試內容。沒有送 Netflix 或 Disney+ 的請求。
5. 用拿掉 `profiles.json` 的假目錄，以免設定檔選單改變按鍵腳本的結果。
6. 比對 log 前，去掉時間欄位（`t`、`epoch`、`latency`、`pos`、各種 `ms`）與暫時路徑，再排序。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 510 passed，3 ignored，0 failed（合併前 493）。`omniplay` 執行檔 17 passed（和合併前相同） |
| clippy | `cargo clippy --release --locked --all-targets -- -D warnings`（platform-merge） | exit 0 |
| 合併與 push | `tools/issue.py merge 211` | `MERGED PR #211 (DEF-DSN-MULTIMAP) as 3f21231; pushed main` |
| `browse --fake` | M3 的只用按鍵腳本（Netflix 20 s、`Esc`、Disney+ 20 s、`Esc`、`Q`），base 與新版 | 2 個都 exit 0。行數 290 對 292。`license released` 都是 2 次 |
| log 差異 | 排序後比對 | 新版多 2 行 `hls <audio／video> map 1/1: segments 1-123 ...`。`init <N> bytes` 改成 `1 init segments <N> bytes`。其他只有時間與畫格數的差異 |
| 簽章與 token | `rg -c 'hmac=\|psid=\|aid=\|did=\|eyJ\|Bearer [A-Za-z0-9]'`，搜尋 log 與暫時目錄 | base 與新版都是 0 個檔案 |
| regress | `tools/regress.sh --base <TD-DSN-PLAY-NITS 的結果>` | `summary pass=16 diff=0`，exit 0 |

- 這次的 `load_max=30.57`（合併）與 `20.93`（實測），本機有不屬於本專案的負載。結果都通過門檻，依決定 79 採用。

## 沒有驗證的項目

- 多個 `EXT-X-MAP` 的切換、有加密與沒有加密的段混合、TS 分段：以 `cargo test`（3 個新的 fixture）與 review 為準。公開測試內容只有 1 個 map。
- 真實帳號的 Disney+ 播放：qa 依 lead 決定 86 與 triage 報告第 8 節核對 playlist 結構。要用帳號時先向 lead 申請租約，不自己播放。

## 交給 qa

- 照 issue #210 的驗收條件。
- `[engine] hls` 的 log 格式改了：多了 `map <i>/<n>` 行，init 的寫法改成 `<n> init segments <N> bytes`。比對時用新的格式。
- REQ-MSV-061：qa 報告附 `rg 'eyJ|Bearer [A-Za-z0-9]'` 與 `rg 'hmac=|psid=|aid=|did='` 的搜尋結果。
