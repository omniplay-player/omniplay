# 測試報告：D1-LOGIN-IDENTITY-2

- **Issue／PR：** issue #180，PR #195（head `a8c4bd9`）
- **Review：** PASS（PR #195 留言）
- **合併 commit：** `cb2e184`（`tools/issue.py merge 195`）
- **版號線：** v0.4.0
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-15

## 改動檔案（合併 commit 相對 main）

```
 docs/usage.md | 16 ++++++++--------
 1 file changed, 8 insertions(+), 8 deletions(-)
```

只有文件。`docs/usage.md` 2.1 節依決定 83 改寫：`--from-browser` 要貼上 `__bam_sdk_access--disney-svod-3d9324fc_prod` 這個鍵的 `context.refreshToken`。`DTCI-DISNEYPLUS.WEB-PROD.token` 改成「不要用這個鍵」。沒有改程式。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| 合併與 push | `tools/issue.py merge 195` | `MERGED PR #195 (D1-LOGIN-IDENTITY-2) as cb2e184; pushed main` |
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 428 passed，2 ignored，0 failed（和合併前相同） |
| clippy | `cargo clippy --release --locked --all-targets -- -D warnings`（platform-merge） | exit 0 |
| 文件寫法 | `node ~/.claude/skills/sttc/scripts/sttc_lint.mjs docs/usage.md` | `0 finding(s)` |
| 舊的鍵 | `rg -c 'DTCI-DISNEYPLUS' docs/usage.md` | 1 行（「不要用這個鍵」） |
| 登入資料 | `rg -c 'eyJ\|[A-Za-z0-9_-]{60,}' docs/usage.md` | 0 筆 |

- 合併經 `tools/lowload.sh --max 99` 取得 `nfperf.lock` 後執行（等待 174 s）。
- 只有文件，沒有跑 regress。

## 沒有驗證的項目

- 真實帳號的 `--from-browser`：lead 安排實測。
- `docs/requirements/multi-service.md` REQ-DSN-032、033 仍寫舊的鍵。這個 PR 沒有改需求文件，由 sa 更新。

## 交給 qa

- 照 issue #180 與 review 的判定。
