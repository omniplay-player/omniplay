# qa 報告：TD-NF-PRF-STALE

- **Issue／PR：** issue #217，PR #218（合併 commit `e4efff9`）
- **版本：** `e4efff9`，用 `git archive` 取出再 build。不是 rc。
- **日期：** 2026-12-16
- **執行環境：** 暫時的 `HOME` 與 `XDG_*`。只用假的 HTTP 回應，沒有送 Netflix 的請求。
- **結論：** PASS（issue #217 的驗收條件）。

## 結果

| 驗收 | 結果 | 證據 |
|---|---|---|
| 切換請求送出前開始的 `details`，切換後才回來：不進快取 | PASS | `details_started_before_switch_not_cached` ok |
| `clear_profile_data()` 之後、`refresh_site()` 完成前開始的抓取：不進快取 | PASS | `details_in_switch_window_not_cached` ok |
| `row` 與 `home` 的同樣情況 | PASS | `row_started_before_switch_not_cached`、`row_in_switch_window_not_cached`、`home_started_before_switch_fetched_again`、`home_in_switch_window_not_cached` ok |
| `refresh_site()` 失敗時回錯誤，快取已清除 | PASS | `switch_then_browse_fails_still_drops_cache` ok |
| 寫入快取都有比對 | PASS | `src/catalog.rs`：`store()` 比對 `profile_epoch`（第 371～374 行），`home` 比對 `profile_epoch` 後才加 `generation`（第 394～411 行），`row` 比對 `generation`（第 503、520、528 行）。`clear_profile_data()` 把 `profile_epoch` 加 1（第 1132 行） |
| 測試穩定 | PASS | `catalog::tests::` 82 個：連跑 100 次 0 次失敗，單執行緒連跑 30 次 0 次失敗 |
| `cargo test`、clippy、regress | PASS | 依 platform 的結果：lib 514 → 520 passed，clippy exit 0，`summary pass=16 diff=0`（`load_max=26.97`，依決定 79 採用） |

## 說明

- qa 第 1 次連跑時，篩選字串也選到 `browse::tests::fake_profiles_switch_home`。這個測試 100 次中失敗 10 次（`src/browse.rs:5489`，`left: 4`，`right: 1`）。
- 這個測試來自 P2（`0306481`），本任務沒有改 `src/browse.rs`。原因：測試從 `HashSet` 任取 1 個片名去搜尋，片名是其他片名的一部分時，搜尋結果多於 1 筆。qa 另外通知 lead，不影響本任務的判定。

## 沒有驗證的項目

- 真實帳號的設定檔切換：lead 決定不做（`qa-stale.md`），併到 P2 的 qa 實測（REQ-PRF-018）。

## 原始資料

- scratchpad 的 `stale.sh`、`stale2.sh`、`stale2.log`、`stale2/fail/`。

## v0.4.0-rc.1 重測

- **版本：** v0.4.0-rc.1（`526e24b`）
- **執行檔：** `~/.local/bin/omniplay-rc`（`/home/foxdie/.local/opt/omniplay/v0.4.0-rc.1/omniplay`，sha256 開頭 `7948add908d8798e`）
- **判定：** PASS（不用帳號的範圍）。帳號實測的判定見本節末的「帳號實測」
- **日期：** 2026-12-17 00:46～00:47
- **執行環境：** 本任務的驗收都是 `cargo test` 與程式碼檢查，沒有執行檔的步驟。程式碼用 `git show 526e24b:src/catalog.rs` 檢查。沒有 build。

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| 程式碼改動 | — | `git diff --stat e4efff9 526e24b -- src/catalog.rs`：231 行加入，18 行刪除 |
| 7 個驗收測試仍在 | PASS | `526e24b` 的 `src/catalog.rs` 有 `switch_then_browse_fails_still_drops_cache`（第 2864 行）、`details_started_before_switch_not_cached`（3026）、`row_started_before_switch_not_cached`（3036）、`home_started_before_switch_fetched_again`（3045）、`details_in_switch_window_not_cached`（3197）、`home_in_switch_window_not_cached`（3215）、`row_in_switch_window_not_cached`（3227） |
| 寫入快取都有比對 | PASS | `store()` 在第 383 行比對 `profile_epoch`。`home` 在第 403、411 行比對 `profile_epoch`，不同時重抓。`Site` 的寫入在第 866、1151 行比對。磁碟快取的寫入在第 1395 行比對。`clear_profile_data()` 在第 1183 行把 `profile_epoch` 加 1 |
| 測試結果 | — | rc 的 `cargo test --release --locked`（platform，`docs/releases/v0.4.0-rc.1.log`，`526e24b`）：lib 587 passed，0 failed，4 ignored。omniplay bin 19 passed。rc 沒有跑 clippy，clippy 以合併時 platform 的結果為準 |
| 連跑 100 次 | PASS | qa-2 用 `git archive 526e24b` build 的 lib 測試執行檔（`cargo test --release --locked --no-run`）。`catalog::tests:: -q` 連跑 100 次：0 次失敗，每次 `91 passed; 0 failed`。加 `--test-threads 1` 連跑 30 次：0 次失敗。負載 19.26～19.64 |
| regress | — | qa-2 的 rc regress：`summary pass=16 diff=0`，`load_max=35.45 lowload=1`（`--max 99 --hold 1`，`--base` 是 platform 的 m187 結果） |

### 沒有重測的項目

- 真實帳號的設定檔切換：要用 Netflix 帳號（併到 P2 的 REQ-PRF-018）。

### 帳號實測

- **租約：** 第 2 段 `RC-v0.4.0-seg2`。Netflix 主租約到 01:49:06 歸還。Disney+ 主租約 01:27:12～02:31:03。
- **執行檔：** `omniplay-rc`（sha256 開頭 `7948add908d8798e`），經主 tree 的 `tools/headless.sh`。
- **其他程序：** 使用者的 `omniplay-dev browse`（PID 22373）全程執行中。照決定 107 第 6 項，不算佔用，沒有停止它。
- **記錄：** log 寫檔前過濾。片名、設定檔名稱、帳號資料只留在 qa 的 scratchpad。截圖寫完報告後刪除。
- **判定：** 未驗證

| 項目 | 判定 | 證據 |
|---|---|---|
| 真實帳號的設定檔切換 | 未驗證（決定 103。`handoff/RC-v0.4.0-pm.md` 第 2 節：promote 不等） | 使用者的 omniplay 程序執行中，不刪除 services.json。2 個服務的設定檔切換都不做 |
| 記住設定檔 | PASS | Netflix `remembered #2`、`#2 in use`、`[catalog] profile #2: already current, no request` |
