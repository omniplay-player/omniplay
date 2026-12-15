# 測試報告：DEF-CDM-CERT-BLOCK

- **Issue／PR：** issue #143，PR #145（head `6c2db93`）
- **Review：** 第 2 輪 PASS（只審解衝突，PR #145 留言）
- **合併 commit：** `7ae9ebc`（`tools/issue.py merge 145`）
- **版號線：** v0.4.0
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-15

## 改動檔案（合併 commit 相對 main）

```
 cdm/shim.cpp                          |   4 +
 src/bin/omniplay/commands/test_hls.rs |   5 +-
 src/cdm.rs                            | 452 +++++++++++++++++++++++++++++++---
 src/testcontent.rs                    | 106 +++-----
 4 files changed, 458 insertions(+), 109 deletions(-)
```

CDM 的 4 個非同步呼叫加 10 秒時限。設定 service certificate 前先檢查格式。CDM 在 privacy mode 時，service certificate 送進同一個 session（REQ-PLAY-086）。

## 檢查程序

1. 第 1 次合併（head `d15f06f`）因為和 DEF-TEST-EXIT 在 `src/bin/omniplay/commands/test_hls.rs` 衝突而停止。swe-86 merge main 後，第 2 輪 review PASS。
2. 合併經 `tools/lowload.sh --max 99` 取得 `nfperf.lock` 後執行（等待 664 s）。
3. 實測用 `../wt/platform-merge` 的 `omniplay` 與 `nfpoc`。它和 `7ae9ebc` 的差異只有文件。
4. 全部經 `tools/lowload.sh --max 4` 執行。每次用新的暫時 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME`。只用公開測試內容（Shaka proxy、Axinom、angel-hls），沒有用 Netflix。
5. regress 的 base 是 DEF-TEST-EXIT 合併後（`58846d6`）的結果檔。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 319 passed，1 ignored，0 failed（合併前 310） |
| clippy | `cargo clippy --release --locked --all-targets -- -D warnings`（platform-merge） | exit 0 |
| 合併與 push | `tools/issue.py merge 145` | `MERGED PR #145 (DEF-CDM-CERT-BLOCK) as 7ae9ebc; pushed main` |
| (2) 格式錯誤 | `NFVIEW_HLS_RAW_CERT=1 timeout -s TERM 90 headless.sh omniplay test-hls cenc 30` | exit 1，共 8 s。log：`service certificate format: SignedMessage type 5, 714 bytes (need field 2)`。畫面顯示錯誤，3 s 後自己關閉（DEF-TEST-EXIT） |
| (3) 不設變數 | `headless.sh omniplay test-hls cenc 30` | exit 0。`first frame` 在 `t=0.600`。`frames: shown=750 dropped=0`，`decode_errors=0` |
| 補充 2：建立情況 C | 暫時目錄：`nfpoc test-license`，再 `test-hls cbcs 15` | 都 exit 0。之後 CDM 目錄有 `common` |
| 補充 2：`nfpoc test-license` | 同一個暫時目錄 | exit 0。`session opened (message type 0, 2 bytes)` 只有 1 次，`service certificate 714 bytes to the same session`，`service certificate installed; session message type 0, 2068 bytes`，5 個 key `usable` |
| 補充 2：`test-play 30` | 同一個暫時目錄，`headless.sh` | exit 0。session 建立只有 1 次，challenge 2176 bytes。`frames: shown=720 dropped=0`，`decode_errors=0` |
| 補充 3：regress | `tools/regress.sh --base <58846d6 的結果>` | `summary pass=16 diff=0`，exit 0。`lowload=1`，`load_max=2.55` |

- regress 第 1 次和上面的實測一起跑，`load_max=5.89`，`lowload=0`，不採用。上表是單獨重跑的結果。
- (2) 的「按 `Q`」：DEF-TEST-EXIT 合併後，`test-hls` 錯誤 3 s 後自己結束，腳本第 12 s 的 `Q` 沒有執行到。按 `Q` 的路徑沒有在這個情況驗證。

## 沒有驗證的項目

- (1) 假 CDM 逾時：以 `cargo test` 為準（上表 319 passed），沒有另外執行。
- (4) 與補充 1、4：review 的程式碼檢查，以 PR 內文與 review 為準。上面的 log 只有種類與位元組數。

## 交給 qa

- 照 REQ-PLAY-086 (1)～(4) 與 issue #143 的補充。
- lead 要求：至少用 1 部 Netflix 片確認 license 正常、播放正常、license 已釋放。`license_challenge`、`update`、`set_server_certificate` 改在 `cdm-call` 執行緒呼叫 CDM，PR 沒有用 Netflix 實測。播放前向 lead 申請租約。
