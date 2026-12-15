# 測試報告：DEF-HOOK-BACKTICK

- **Issue／PR：** issue #196，PR #197（head `35ea3b4`）
- **Review：** 第 3 輪 PASS（PR #197 留言）
- **合併 commit：** `bae709a`（`tools/issue.py merge 197`）
- **版號線：** v0.4.0
- **工具鏈：** rustc 1.100.1，cargo 1.100.1，Python 3.14.10
- **日期：** 2026-12-15

## 改動檔案（合併 commit 相對 main）

```
 tools/hooks/display_guard.py      |  92 +++++++++++++++++++++++++-------
 tools/hooks/test_display_guard.py | 109 ++++++++++++++++++++++++++++++++++++++
 2 files changed, 183 insertions(+), 18 deletions(-)
```

播放 hook 遇到命令替換（反引號、`<(...)`、`>(...)`）與 here-string 時，不論持有哪個租約都拒絕。`test-play`、`--fake`、`probe`、`login`、`catalog` 照舊放行。只改 `tools/hooks/`，沒有改 Rust 程式。

## 檢查程序

1. 合併經 `tools/lowload.sh --max 99` 取得 `nfperf.lock` 後執行（等待 58 s），再執行 `tools/issue.py merge 197`。
2. `issue.py` 合併並 push 後，在 PR 留言時 GitHub 回 GraphQL 錯誤，工具停止。platform 手動完成剩下的步驟：PR #197 的留言、issue #196 的標籤（`role:qa`、`status:merged`）、關閉 issue #196。
3. 合併後，在主 tree 執行 hook 與租約工具的測試。租約工具用暫時的 `NF_LEASE_DIR`。
4. 沒有播放任何服務的內容，沒有發放或歸還租約。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 428 passed，2 ignored，0 failed（和合併前相同） |
| clippy | `cargo clippy --release --locked --all-targets -- -D warnings`（platform-merge） | exit 0 |
| 合併與 push | `tools/issue.py merge 197` | main 是 `bae709a`，和 `origin/main` 相同。PR #197 的狀態是 `MERGED` |
| 條件 1～3：hook | `python3 -I tools/hooks/test_display_guard.py` | `Ran 30 tests`，`OK`（DEF-HOOK-SVC 合併時 21） |
| 租約工具 | `NF_LEASE_DIR=<暫時目錄> python3 -I tools/test_nflease.py` | `Ran 9 tests`，`OK` |
| 真的狀態檔 | `stat ~/.local/state/nfplay/lease.json` | 修改時間 08:40:32，沒有改變 |

- 新的 hook 已在主 tree 生效。
- 沒有改 Rust 程式，所以沒有跑 regress。

## 沒有驗證的項目

- 條件 3 的改前改後判斷表與條件 4 的 3 種繞過寫法：以 PR 內文與 review 為準。

## 交給 qa

- 照 issue #196 的驗收條件。
- `handoff/NETFLIX-SESSION.md` 的已知缺口一節由 lead 更新。
