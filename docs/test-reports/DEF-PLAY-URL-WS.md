# 測試報告：DEF-PLAY-URL-WS

- **Issue／PR：** issue #163，PR #168（head `95f5571`）
- **Review：** PASS（PR #168 留言）
- **合併 commit：** `1bc528d`（`tools/issue.py merge 168`）
- **版號線：** v0.4.0
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-15

## 改動檔案（合併 commit 相對 main）

```
 src/bin/omniplay/commands/play.rs | 48 ++++++++++++++++++++++++++++++++-------
 1 file changed, 40 insertions(+), 8 deletions(-)
```

`play` 的參數先去掉前後空白再解析。錯誤訊息裡的 userinfo 換成 `<redacted>`，解析失敗的參數也一樣。

## 檢查程序

1. 合併經 `tools/lowload.sh --max 99` 取得 `nfperf.lock` 後執行（等待 242 s），再執行 `tools/issue.py merge 168`。
2. 合併後，把 platform-merge 的 `omniplay`（`29af9ff`，程式和 `1bc528d` 相同）複製出來實測。
3. 經 `tools/lowload.sh --max 4` 執行。用新的暫時 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME`。沒有播放，沒有對服務送出請求。
4. regress 的 base 是 D1-CATALOG 合併後（`3f897cb`）的結果檔。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 395 passed，2 ignored，0 failed。`omniplay` 執行檔 10 passed（合併前 9） |
| clippy | `cargo clippy --release --locked --all-targets -- -D warnings`（platform-merge） | exit 0 |
| 合併與 push | `tools/issue.py merge 168` | `MERGED PR #168 (DEF-PLAY-URL-WS) as 1bc528d; pushed main` |
| 開頭空白 | `headless.sh omniplay play ' https://user:pw@evil.com/x'` | exit 2。`無法播放：不認得的網址或 id：https://<redacted>@evil.com/x。…` |
| 開頭 Tab | 同上，參數開頭是 Tab | exit 2。訊息同上 |
| 解析失敗 | `headless.sh omniplay play 'https://user:pw@[bad'` | exit 2。`無法播放：不認得的網址或 id：https://<redacted>@[bad。…` |
| regress | `tools/regress.sh --base <3f897cb 的結果>` | `summary pass=16 diff=0`，exit 0。`lowload=0`，`load_max=4.54`（決定 79） |

- 3 個參數的輸出用 `rg 'user|pw@'` 搜尋，都是 0 筆。
- regress 通過門檻，依決定 79 採用 `lowload=0` 的結果。原因是本機有 3 個不屬於本專案的 `qemu-system-x86`。

## 沒有驗證的項目

- 前後有空白的 Netflix 網址判定成 Netflix、id 123：要播放，以 `cargo test` 為準。

## 交給 qa

- 照 issue #163 的驗收條件。
