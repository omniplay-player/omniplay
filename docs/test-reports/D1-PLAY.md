# 測試報告：D1-PLAY

- **Issue／PR：** issue #154，PR #155（head `c6eb62b`）
- **Review：** PASS（PR #155 留言）
- **合併 commit：** `25944b4`（`tools/issue.py merge 155`）
- **版號線：** v0.4.0
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-15

## 改動檔案（合併 commit 相對 main）

```
 docs/usage.md                                 |   54 +-
 src/bin/omniplay/commands/mod.rs              |    4 +-
 src/bin/omniplay/commands/play.rs             |  129 ++-
 src/cdm.rs                                    |  111 ++-
 src/disney_auth.rs                            |   79 +-
 src/disney_play.rs                            | 1068 +++++++++++++++++++++++++
 src/hls.rs                                    |   33 +-
 src/hls/tests.rs                              |   58 ++
 src/lib.rs                                    |    1 +
 src/playreport.rs                             |   32 +-
 src/testcontent.rs                            |   67 +-
 tests/fixtures/disney/（8 個 JSON）           |   36 +
 19 files changed, 1585 insertions(+), 87 deletions(-)
```

新增 Disney+ 播放：播放網址、license、release、進度回報、錯誤訊息。privacy mode 的 license 流程改成共用函式，測試內容與 Disney+ 都呼叫它。

## 檢查程序

1. 合併前，把 platform-merge 的 `omniplay`（`9be20de` 的程式）複製成 base。
2. 合併經 `tools/lowload.sh --max 99` 取得 `nfperf.lock` 後執行（等待 730 s），再執行 `tools/issue.py merge 155`。
3. 合併後，把 platform-merge 的 `omniplay` 與 `nfpoc`（`03306a5`，程式和 `25944b4` 相同）複製出來實測。
4. 全部經 `tools/lowload.sh --max 4` 執行。每次用新的暫時 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME`。只用公開測試內容（Sintel、angel-hls、Axinom）。沒有對 Disney+ 送出請求。
5. regress 的 base 是 D1-LOGIN 合併後（`9be20de`）的結果檔。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 351 passed，2 ignored，0 failed（合併前 334） |
| clippy | `cargo clippy --release --locked --all-targets -- -D warnings`（platform-merge） | exit 0 |
| 合併與 push | `tools/issue.py merge 155` | `MERGED PR #155 (D1-PLAY) as 25944b4; pushed main` |
| help | `omniplay --help` | exit 0。`login <service>  log in (services: netflix, disney)` |
| `test-play 30` | 空的 CDM 目錄，`headless.sh` | exit 0。`frames: shown=720 dropped=0`，`decode_errors=0` |
| `test-hls cenc 30` | 空的 CDM 目錄，`headless.sh` | exit 0。`frames: shown=750 dropped=0`，`decode_errors=0` |
| 建立有 `common` 的 CDM 目錄 | `nfpoc test-license`，再 `test-hls cbcs 15` | 都 exit 0。之後 CDM 目錄有 `common` |
| 第 5 點：`test-play 30`（privacy mode） | 同一個暫時目錄 | exit 0。`session opened (message type 0, 2 bytes)` 1 次，`service certificate 714 bytes to the same session (privacy mode)`，`service certificate installed; session message type 0, 2176 bytes`。`frames: shown=720 dropped=0`，`decode_errors=0` |
| 第 5 點：`test-hls cenc 30`（privacy mode） | 同一個暫時目錄 | exit 0。session 建立 1 次，privacy mode 的 log 同上（2068 bytes）。`frames: shown=750 dropped=0`，`decode_errors=0` |
| regress | `tools/regress.sh --base <9be20de 的結果>` | `summary pass=16 diff=0`，exit 0。`lowload=1`，`load_max=3.83` |

- 上面的播放項目跑了 2 次，結果相同。2 次的 `load_max` 是 4.12 與 4.38，`lowload=0`。原因是本機有 3 個不屬於本專案的 `qemu-system-x86` 持續使用 CPU。這些項目只看結束碼、畫面數與 log，不看時間，所以採用。表內是第 2 次的結果。
- 測試內容的 log 是 `license end (... no release request)`，沒有 `license released`。`license released` 只在 Disney+ 的路徑，要由 qa 實測。

## 沒有驗證的項目

- Disney+ 的播放、license、release、進度回報、錯誤截圖（第 3、6～8 點）：要用真實帳號，由 qa 實測。以 `cargo test`（351 passed）與 review 為準。
- 第 9～11 點（機密、身分、對服務的請求）：review 的程式碼檢查，以 PR 內文與 review 為準。

## 交給 qa

- 照 issue #154 的驗收條件與 lead 的 review 重點。播放前向 lead 申請租約。
- privacy mode 的 log 比對用新字串 `[cdm] service certificate ... (privacy mode)`（lead，nit 2）。
- release 以 `drop` 加結束事件加 log `license released` 為準（lead 決定，不另外呼叫 `CloseSession`）。
