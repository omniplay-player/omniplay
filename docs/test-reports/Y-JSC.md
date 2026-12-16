# 測試報告：Y-JSC

- **Issue／PR：** issue #183，PR #187（head `f4daad9`）
- **Review：** PASS（PR #187 review 留言，head `f4daad9`）
- **合併 commit：** `3a312f8`（`tools/issue.py merge 187`）
- **版號線：** v0.5.0（v0.4.0 切線後合併）
- **日期：** 2026-12-17

## 改動檔案（合併 commit 相對 main）

```
 Cargo.lock                                      |   43 +-
 Cargo.toml                                      |    1 +
 src/lib.rs                                      |    1 +
 src/youtube_jsc.rs                              | 1352 +++++++++++++++++++++++
 tests/fixtures/youtube/synthetic_a_base.js      |   25 +
 tests/fixtures/youtube/synthetic_b_base.js      |   16 +
 tests/fixtures/youtube/synthetic_limits_base.js |    9 +
 7 files changed, 1446 insertions(+), 1 deletion(-)
```

`src/youtube_jsc.rs` 是新模組。現在只有 `src/lib.rs` 引用它，`omniplay` 的指令沒有呼叫它。

## 檢查程序

1. 合併前確認 PR head 是 `f4daad9`。
2. 合併經 `tools/lowload.sh --max 99 --hold 1` 取得 `nfperf.lock` 後執行（等待 310 s），再執行 `tools/issue.py merge 187`。
3. 從 `../wt/platform-merge` 複製執行檔。確認它的 `src` 和合併 commit 相同：`git diff --name-only <platform-merge HEAD> HEAD` 去掉 `docs`、`tasks`、`handoff` 後是 0 個檔。
4. 用 `tools/regress.sh` 比較新執行檔與前次結果（DEF-UX-NEXT-TRANSITION 的 `regress.txt`）。改前的執行檔是 `fcd15ac` 的程式。`fcd15ac` 到 `aa7b37e`（合併前的 main）的 `src`、`Cargo.toml`、`Cargo.lock` 沒有差異。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build、test、clippy | `tools/issue.py merge 187`（platform-merge） | 都通過。lib 599 passed，4 ignored，0 failed（改前 587 passed）。`omniplay` 執行檔 19 passed。log `docs/test-reports/.merge-PR-187.log` |
| `youtube_jsc` 測試 | 同上 | 12 項都是 `ok` |
| 合併與 push | 同上 | `MERGED PR #187 (Y-JSC) as 3a312f8; pushed main` |
| regress | `tools/regress.sh --bin <新> --base <前次>` | `summary pass=16 diff=0`。`load_max` 是 38.14，本機有不屬於本專案的負載，依決定 79 採用 |
| 執行檔大小 | `ls -l` | 改前 30363576 bytes，改後 30383688 bytes，多 20112 bytes |
| REQ-YT-004 | `git ls-files \| rg base.js` | 只有 3 個合成檔：`synthetic_a_base.js`、`synthetic_b_base.js`、`synthetic_limits_base.js` |

- 指令沒有呼叫新模組，所以不跑 `--fake` 實測。

## 沒有驗證的項目

- 真實 YouTube `base.js` 的執行：REQ-YT-004 規定 repo 只放合成檔案，platform 不下載真實檔案。
