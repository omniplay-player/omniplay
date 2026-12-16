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
