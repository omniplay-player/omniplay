# 測試報告：Y-ADS

- **Issue／PR：** issue #199，PR #201（head `22b1809`）
- **Review：** PASS（PR #201 留言）
- **合併 commit：** `e88b226`（`tools/issue.py merge 201 --force`）
- **版號線：** 研究任務，不列版本
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-15

## 改動檔案（合併 commit 相對 main）

```
 docs/youtube/research-ads.md | 479 +++++++++++++++++++++++++++++++++++
 1 file changed, 479 insertions(+)
```

研究文件：免費帳號的廣告怎麼經 SABR 送來，以及網頁用戶端送出的廣告回報請求（REQ-YT-030）。沒有改程式。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| 合併與 push | `tools/issue.py merge 201 --force` | `MERGED PR #201 (Y-ADS) as e88b226; pushed main` |
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 461 passed，2 ignored，0 failed（和合併前的 main 相同，含 M2） |
| clippy | `cargo clippy --release --locked --all-targets -- -D warnings`（platform-merge） | exit 0 |
| 文件寫法 | `node ~/.claude/skills/sttc/scripts/sttc_lint.mjs docs/youtube/research-ads.md` | `0 finding(s)` |
| 登入資料 | `rg -c 'SAPISID\|__Secure-\|cookie=\|Bearer [A-Za-z0-9]' docs/youtube/research-ads.md` | 0 筆 |

- 研究任務照規則用 `--force` 合併，不等 v0.4.0 切線。
- 合併經 `tools/lowload.sh --max 99` 取得 `nfperf.lock` 後執行（等待 320 s）。
- 只有文件，沒有跑 regress。

## 沒有驗證的項目

- 文件內容的正確性：以 review 為準。

## 交給 qa

- 研究任務，照 issue #199 與 review 的判定。
