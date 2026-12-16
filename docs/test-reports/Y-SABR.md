# 測試報告：Y-SABR

- **Issue／PR：** issue #190，PR #191（head `09a210e`）
- **Review：** PASS（`20ef18d`），合併 main 後重審 PASS（`09a210e`，issue #190 lead 留言）
- **合併 commit：** `2a5e887`（`tools/issue.py merge 191`）
- **版號線：** v0.5.0
- **日期：** 2026-12-17

## 改動檔案（合併 commit 相對 main）

```
 Cargo.lock                                 |   24 +
 Cargo.toml                                 |    1 +
 proto/youtube/sabr.proto                   |  228 +++++
 src/lib.rs                                 |    1 +
 src/youtube_sabr.rs                        | 1334 ++++++++++++++++++++++++++++
 tests/fixtures/youtube/gen_sabr_fixture.py |  145 +++
 tests/fixtures/youtube/sabr_response.ump   |  Bin 0 -> 25703 bytes
```

`src/youtube_sabr.rs` 是新模組。現在只有 `src/lib.rs` 引用它，`omniplay` 的指令沒有呼叫它。新相依套件：`prost` 0.14.6（`Cargo.lock` 多 `prost`、`prost-derive`）。

## 機械式衝突（lead 決定 107）

Y-JSC（`3a312f8`）合併後，本分支和 main 在 `src/lib.rs` 的 `pub mod` 清單衝突。platform 在 `../wt/platform-merge` 把 main 合併進分支，2 行都保留，照字母序：

```
pub mod youtube_jsc;
pub mod youtube_sabr;
```

- 其他檔案自動合併。`Cargo.lock` 相對 main 只多 `prost`、`prost-derive`，沒有刪除或升級。
- 驗證：build 與 clippy `-D warnings` 都通過，沒有 `unused` 警告。`cargo test` lib 688 passed。regress `pass=16 diff=0`。
- commit `09a210e`（parent `20ef18d` 與 `9c2af75`），push 到 `Y-SABR`。lead 重審 PASS 後合併。

## 檢查程序

1. 合併前確認 PR head 是 `09a210e`。`git merge-tree` 對 main 沒有衝突。
2. 合併經 `tools/lowload.sh --max 99 --hold 1` 取得 `nfperf.lock` 後執行（等待 1 s），再執行 `tools/issue.py merge 191`。
3. regress 用 `09a210e` 的執行檔。`09a210e` 和 `2a5e887` 之間沒有 `src` 的差異。比較對象是 TD-MSV-LAZY 合併後的結果。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build、test、clippy | `tools/issue.py merge 191`（platform-merge） | 都通過。lib 688 passed，4 ignored，0 failed（前次 674）。`omniplay` 執行檔 23 passed。log `docs/test-reports/.merge-PR-191.log` |
| `youtube_sabr` 測試 | 同上 | 14 項都是 `ok` |
| 合併與 push | 同上 | `MERGED PR #191 (Y-SABR) as 2a5e887; pushed main` |
| regress | `tools/regress.sh --bin <新> --base <前次>` | `summary pass=16 diff=0`。`load_max` 是 42.47，本機有不屬於本專案的負載，依決定 79 採用 |
| 執行檔大小 | `ls -l` | 前次 30667176 bytes，改後 30687016 bytes，多 19840 bytes |

- 指令沒有呼叫新模組，所以不跑 `--fake` 實測。

## 沒有驗證的項目

- 真實 YouTube 的 SABR 回應：測試只用合成的 UMP 資料（`gen_sabr_fixture.py` 產生），platform 不送 YouTube 請求。
