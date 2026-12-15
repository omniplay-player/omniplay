# 測試報告：DEF-PLAY-URL

- **Issue／PR：** issue #159，PR #162（head `6a18b40`）
- **Review：** 第 2 輪 PASS（PR #162 留言）
- **合併 commit：** `14b53bf`（`tools/issue.py merge 162`）
- **版號線：** v0.4.0
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-15

## 改動檔案（合併 commit 相對 main）

```
 Cargo.lock                        |   1 +
 Cargo.toml                        |   1 +
 src/bin/omniplay/commands/play.rs | 135 +++++++++++++++++++++++++++++++++-----
 3 files changed, 120 insertions(+), 17 deletions(-)
```

`play` 的網址依 RFC 3986 拆出 host 後再判斷服務。新增相依套件 `url = "2.5.9"`。

## 檢查程序

1. 合併經 `tools/lowload.sh --max 99` 取得 `nfperf.lock` 後執行（等待 363 s），再執行 `tools/issue.py merge 162`。
2. 合併後，把 platform-merge 的 `omniplay`（`831d920`，程式和 `14b53bf` 相同）複製出來實測。
3. 全部經 `tools/lowload.sh --max 4` 執行。每次用新的暫時 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME`。沒有播 Netflix。
4. regress 的 base 是 TD-PSS-VULKAN 合併後（`388bccd`）的結果檔。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 362 passed，2 ignored，0 failed。`omniplay` 執行檔的單元測試 9 passed（合併前 5） |
| clippy | `cargo clippy --release --locked --all-targets -- -D warnings`（platform-merge） | exit 0 |
| 合併與 push | `tools/issue.py merge 162` | `MERGED PR #162 (DEF-PLAY-URL) as 14b53bf; pushed main` |
| 網址 1 | `headless.sh omniplay play 'https://x#.netflix.com/watch/123'` | exit 2。`無法播放：不認得的網址或 id：https://x。…` |
| 網址 2 | `headless.sh omniplay play 'https://evil.com?.netflix.com/watch/1'` | exit 2。`無法播放：不認得的網址或 id：https://evil.com。…` |
| 網址 3 | `headless.sh omniplay play 'https://user@evil.com/watch/1'` | exit 2。`無法播放：不認得的網址或 id：https://evil.com/watch/1。…`（不含 `user@`） |
| regress | `tools/regress.sh --base <388bccd 的結果>` | `summary pass=16 diff=0`，exit 0。`lowload=1`，`load_max=3.45` |

- 3 個網址都沒有開始播放，沒有對服務送出請求。錯誤訊息後面列出可用的網址格式（Netflix 與 Disney+）。
- regress 第 1 次指定的 base 檔還沒產生，exit 2，不採用。上表是重跑的結果。

## 交給 qa

- 照 issue #159 的驗收條件。用主 tree 的執行檔實測上面 3 個網址的輸出與結束碼 2。程式拒絕這些網址，不播放，不需要租約（lead）。
