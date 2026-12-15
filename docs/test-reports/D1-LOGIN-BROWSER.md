# 測試報告：D1-LOGIN-BROWSER

- **Issue／PR：** issue #166，PR #171（head `07d2fdc`）
- **Review：** PASS（PR #171 留言）
- **合併 commit：** `34f23e6`（`tools/issue.py merge 171`）
- **版號線：** v0.4.0
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-15

## 改動檔案（合併 commit 相對 main）

```
 docs/usage.md                      |  63 ++++++++-
 src/bin/omniplay/commands/login.rs |  68 ++++++++--
 src/bin/omniplay/commands/mod.rs   |   4 +-
 src/disney_auth.rs                 | 266 ++++++++++++++++++++++++++++++++++---
 4 files changed, 370 insertions(+), 31 deletions(-)
```

新增 `omniplay login disney --from-browser`：使用者貼上網頁版的 refresh token，程式換新後存成登入資料（REQ-DSN-032、033）。

## 檢查程序

1. 合併經 `tools/lowload.sh --max 99` 取得 `nfperf.lock` 後執行（等待 569 s），再執行 `tools/issue.py merge 171`。
2. 合併後，把 platform-merge 的 `omniplay`（`fde5922`，程式和 `34f23e6` 相同）複製出來實測。
3. 經 `tools/lowload.sh --max 4` 執行（`lowload=1`，`load_max=3.29`）。用新的暫時 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME`。
4. 沒有貼上真的 token，沒有對 Disney+ 送出請求。
5. regress 的 base 是 DEF-PLAY-URL-WS 合併後（`1bc528d`）的結果檔。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 401 passed，2 ignored，0 failed（合併前 395）。`omniplay` 執行檔 12 passed（合併前 10） |
| clippy | `cargo clippy --release --locked --all-targets -- -D warnings`（platform-merge） | exit 0 |
| 合併與 push | `tools/issue.py merge 171` | `MERGED PR #171 (D1-LOGIN-BROWSER) as 34f23e6; pushed main` |
| 文件寫法 | `node ~/.claude/skills/sttc/scripts/sttc_lint.mjs docs/usage.md` | `0 finding(s)` |
| help | `omniplay --help` | exit 0。`login <service> [--from-browser]  log in (services: netflix, disney; disney --from-browser: paste the web refresh token)` |
| 沒有終端機 | `omniplay login disney --from-browser < /dev/null` | exit 1。`Disney+: 沒有輸入 refresh token，沒有送出。` |
| 不存在的服務 | `omniplay login bogus` | exit 2 |
| 登入資料 | 暫時 `HOME` 內的檔案 | 沒有任何檔案 |
| regress | `tools/regress.sh --base <1bc528d 的結果>` | `summary pass=16 diff=0`，exit 0 |

- 沒有終端機的情況：背景執行沒有 `/dev/tty`，程式照設計改讀 stdin（`src/disney_auth.rs:905`）。stdin 是空的，所以不送請求，結束碼 1。

## 沒有驗證的項目

- 條件 1（換新成功與失敗、`Device` token、輸入格式、`tcgetattr` 失敗、取消結束碼 130）：以 `cargo test`（用假的 HTTP 回應與輸入來源）與 review 為準。
- 條件 2（log 不含 token）：以 PR 內文與 review 為準。
- 真實帳號的 `--from-browser`：lead 在合併後安排使用者實測。
- review 非阻擋事項 A、B 在密碼登入修好時一起處理，C 在 lead 實測時留意，D 不處理（lead）。

## 交給 qa

- 照 issue #166 的驗收條件（REQ-DSN-032、033）。
