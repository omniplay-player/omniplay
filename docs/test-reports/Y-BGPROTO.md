# 測試報告：Y-BGPROTO

- **Issue／PR：** issue #193，PR #194（head `435f13c`）
- **Review：** PASS（`8cb89ad`），合併 main 後重審 PASS（`435f13c`，issue #193 lead 留言）
- **合併 commit：** `31d8163`（`tools/issue.py merge 194`）
- **版號線：** v0.5.0
- **日期：** 2026-12-17

## 改動檔案（合併 commit 相對 main）

```
 Cargo.lock                                    | 499 ++++++++++++++++++++++++++
 Cargo.toml                                    |  18 +
 src/bin/omniplay-ytbg/main.rs                 | 318 ++++++++++++++++
 src/lib.rs                                    |   1 +
 src/youtube_bg.rs                             | 487 +++++++++++++++++++++++++
 tests/fixtures/youtube/bgproto_fake_helper.sh |  22 ++
 tests/fixtures/youtube/bgproto_ok.json        |   1 +
```

- `src/youtube_bg.rs` 是新模組。現在只有 `src/lib.rs` 引用它，`omniplay` 的指令沒有呼叫它。
- `omniplay-ytbg` 是新的輔助程式，只在 feature `ytbg` 開啟時 build。預設的 build 不需要 WebKitGTK。
- 新相依套件（都是 optional，只給 `ytbg`）：`gtk` 0.19.0、`javascriptcore-rs` 2.1.0、`soup3` 0.9.0、`webkit2gtk` 3.1.0。`Cargo.lock` 多 40 個套件。

## 機械式衝突（lead 決定 107）

Y-JSC 與 Y-SABR 合併後，本分支和 main 在 `src/lib.rs` 的 `pub mod` 清單衝突。platform 在 `../wt/platform-merge` 把 main 合併進分支，3 行都保留，照字母序：

```
pub mod youtube_bg;
pub mod youtube_jsc;
pub mod youtube_sabr;
```

- 其他檔案自動合併。`Cargo.lock` 相對 main 只多 40 個套件，沒有刪除或升級。
- 驗證：build 與 clippy `-D warnings` 都通過，沒有 `unused` 警告。`cargo test` lib 697 passed。regress `pass=16 diff=0`。
- commit `435f13c`（parent `8cb89ad` 與 `9088551`），push 到 `Y-BGPROTO`。lead 重審 PASS 後合併。

## 檢查程序

1. 合併前確認 PR head 是 `435f13c`。`git merge-tree` 對 main 沒有衝突。
2. 合併經 `tools/lowload.sh --max 99 --hold 1` 取得 `nfperf.lock` 後執行（等待 55 s），再執行 `tools/issue.py merge 194`。
3. regress 用 `435f13c` 的執行檔。`435f13c` 和 `31d8163` 之間沒有 `src` 的差異。比較對象是 Y-SABR 合併後的結果。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build、test、clippy | `tools/issue.py merge 194`（platform-merge，預設 feature） | 都通過。lib 697 passed，4 ignored，0 failed（前次 688）。`omniplay` 執行檔 23 passed。log `docs/test-reports/.merge-PR-194.log` |
| `youtube_bg` 測試 | 同上 | 9 項都是 `ok` |
| 合併與 push | 同上 | `MERGED PR #194 (Y-BGPROTO) as 31d8163; pushed main` |
| regress | `tools/regress.sh --bin <新> --base <前次>` | `summary pass=16 diff=0`。`load_max` 是 42.09，本機有不屬於本專案的負載，依決定 79 採用 |
| 執行檔大小 | `ls -l` | 前次 30687016 bytes，改後 30734440 bytes，多 47424 bytes |

- 指令沒有呼叫新模組，所以不跑 `--fake` 實測。

## 沒有驗證的項目

- `--features ytbg` 的 build 與 `omniplay-ytbg`：合併流程只 build 預設 feature。這部分以 PR #194 的結果為準。
- 真實 YouTube 的 PO token：要帳號與網路，platform 不送 YouTube 請求。由 qa 依 REQ-YT-021、026、027 實測。
