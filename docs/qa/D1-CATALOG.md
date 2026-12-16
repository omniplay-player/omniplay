# qa 報告：D1-CATALOG

- **Issue／PR：** issue #146，PR #147（合併 commit `3f897cb`）
- **版本：** 改前 `23e61ce`（合併 commit 的第 1 個 parent），改後 `3f897cb`。2 版都用 `git archive` 取出，各自 build。不是 rc。
- **日期：** 2026-12-16
- **執行環境：** 每次執行用新的暫時 `HOME` 與 `XDG_*`。只用 `browse --fake` 與 Sintel。開視窗的指令加主 tree 的 `tools/headless.sh` 字首。沒有對 Disney+ 送出請求，沒有讀登入資料。
- **結論：** PASS（驗收 1～6）。真實帳號的比對（研究 T9）不在本次範圍。

## 結果

| 條件 | 結果 | 證據 |
|---|---|---|
| 1 7 個 `Source` 函式 | PASS | `disney_catalog::tests` 16 個都 ok。含首頁（`home_rows_names_ranks_ids`、`home_limits_rows_and_items`）、詳細（`details_movie`、`details_show_and_seasons`）、集（`episodes_paging`）、搜尋（`search_results`）、繼續觀看（`continue_watching_row`）、整排的分頁（`row_paging_has_more_and_offset`） |
| 2 海報不含 token | PASS | `posters_have_no_token` ok |
| 3 User-Agent | PASS | `request_headers_chrome_linux` ok。`git grep -i 'android\|shield\|com.disney.disneyplus' 3f897cb -- src/disney_catalog.rs`：0 筆 |
| 4 log 不含 token | PASS | `token_not_in_errors_or_logs`、`token_error_sends_nothing` ok。`tests/fixtures/disney` 搜尋 `eyJ`、`Bearer <字>`：0 個檔。qa 的全部 log 搜尋同樣的樣式：0 個檔 |
| 5 `browse --fake`（A） | PASS | 首頁、詳細頁、播放第 1 集、返回、搜尋 `sintel`、結束。改前與改後各 60 行（去掉時間欄位後排序）。去掉暫時目錄名稱後 diff 0 行 |
| 5 `browse --fake`（B，換季） | PASS | 搜尋「接力」、開詳細頁、換到第 2 季（`season index=1 number=2`，`episodes ready ... count=4`）、播放第 2 季第 1 集（`play request id=89000201`）。改前與改後各 70 行，去掉暫時目錄名稱後 diff 0 行。第 1 季與第 2 季的截圖逐像素比較：`AE=0` |
| 5 regress | PASS | 改前：`lowload=1`（`--max 99 --hold 1`，`load_max=37.10`）。改後用 `--base <改前的結果>`：`summary pass=16 diff=0`，`load_max=13.22`，`lowload=1`（`--max 99`） |
| 6 `cargo test` | PASS | 改前 lib 377 passed，改後 395 passed，都是 0 failed、2 ignored。clippy 以 platform 的報告為準（exit 0），qa 沒有執行 |
| 相依套件 | PASS | `Cargo.toml`、`Cargo.lock` 沒有改動 |

## 說明

- regress 依決定 79 與 lead 的指示（2026-12-16）用 `lowload.sh --max 99 --hold 1` 執行。2 次的負載都很高（`load_max` 37.10 與 13.22），結果全部 PASS，所以採用。
- 改後的 regress 用 `--no-lock`。原因：另一個 session 的 `lowload.sh --max 4` 占著 `nfperf.lock` 超過 4 小時，qa 已通知 lead。第 1 次等鎖 14400 s 後逾時，qa 重新 build 改後的版本再跑。
- 搜尋 `sintel` 在改前與改後都是 `count=0 (沒有結果)`，和 platform 的流程相同。

## 沒有驗證的項目

- 研究 T9（真實帳號的目錄比對、繼續觀看的 `setId`）：要 Disney+ 登入與 lead 安排。
- 條件 1～4 只用假回應的 `cargo test`，qa 沒有對 Disney+ 送請求。

## 原始資料

- scratchpad 的 `cat.sh`、`cat.log`、`cat/`（build、test、`browse --fake` 的 log 與截圖）。
- regress：scratchpad 的 `catr.sh`、`catr/`（改前）、`catr2.sh`、`catr2/`（改後）。
