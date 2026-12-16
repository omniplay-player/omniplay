# 測試報告：UX-NAV-DSN

- **Issue／PR：** issue #259，PR #261（head `0fc18aa`）
- **Review：** PASS（issue #259 lead 留言）
- **合併 commit：** `9cc3af8`（`tools/issue.py merge 261`）
- **版號線：** v0.5.0（在 UX-NAV-BAR `8e5dab9` 之後合併）
- **日期：** 2026-12-17

## 改動檔案（合併 commit 相對 main）

```
 docs/usage.md                                   |  10 +-
 src/bin/omniplay/commands/browse.rs             |  16 ++
 src/browse.rs                                   |  18 +-
 src/catalog_cache.rs                            |   8 +-
 src/disney_catalog.rs                           | 268 ++++++++++++++++++++++--
 src/netdelay.rs                                 |  31 ++-
 tests/fixtures/disney/                          | 9 個檔
```

## 檢查程序

1. 合併前確認 PR head 是 `0fc18aa`。`git merge-tree` 對 UX-NAV-BAR 合併後的 main 沒有衝突。
2. 合併經 `tools/lowload.sh --max 99 --hold 1` 取得 `nfperf.lock` 後執行（等待 1 s），再執行 `tools/issue.py merge 261`。
3. 從 `../wt/platform-merge` 複製執行檔。它的 `src` 和合併 commit 相同。
4. 改前與改後的執行檔跑同一個 `--fake` 腳本。改前是 UX-NAV-BAR 合併後的執行檔。腳本點頂端列 5 頁，在語言頁開詳細頁再返回，再回首頁。用主 tree 的 `tools/headless.sh`，暫時的 `HOME` 與 `XDG_*`。2 份 log 去掉時間與路徑後比較。
5. 用 `tools/regress.sh` 比較新執行檔與 UX-NAV-BAR 合併後的結果。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build、test、clippy | `tools/issue.py merge 261`（platform-merge） | 都通過。lib 641 passed，4 ignored，0 failed（改前 632）。`omniplay` 執行檔 20 passed（改前 19）。log `docs/test-reports/.merge-PR-261.log` |
| 合併與 push | 同上 | `MERGED PR #261 (UX-NAV-DSN) as 9cc3af8; pushed main` |
| `--fake` 改前與改後 | 同一個腳本 | 結束碼都是 0。log 只有下方 2 行不同，是本任務加的 `page=<名稱>`。`panic`、`error`、`warn` 0 行 |
| regress | `tools/regress.sh --bin <新> --base <前次>` | `summary pass=16 diff=0`。`load_max` 是 35.06，本機有不屬於本專案的負載，依決定 79 採用 |
| 執行檔大小 | `ls -l` | 改前 30564832 bytes，改後 30546016 bytes，少 18816 bytes |

```
< [catalog_cache] service=disney wrote titles=17
< [catalog_cache] service=netflix wrote titles=170
> [catalog_cache] service=disney page=home wrote titles=17
> [catalog_cache] service=netflix page=home wrote titles=170
```

## 沒有驗證的項目

- Disney+ 真實帳號的節目、電影、片單頁：`--fake` 的假 `Source` 不經 `DisneyCatalog`。3 頁的 `refId` 與換頁以 `cargo test` 的假回應驗證。真實帳號由 qa 實測。
