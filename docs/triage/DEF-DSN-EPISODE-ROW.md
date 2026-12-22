# DEF-DSN-EPISODE-ROW：Disney+ 詳細頁沒有集名列

- 日期：2026-12-23
- 交接單：`wt/lead-build/dsn-episode-row-pm-triage.md`
- 範圍：讀程式（main `350ae549`）、需求 REQ-DSN-041、qa 報告 `docs/qa/DSN-PROGRESS-READ.md`。沒有送 Disney+ 的請求，不用租約。

## 1. 結論

- **集名列只讀 `card current` 的結果，而 Disney+ 沒有實作 `card current`。**
  - 詳細頁的集名列（REQ-UX-067）與進度行（REQ-UX-077）都由 `details_current` 決定。它只讀 `Model.cur`，也就是 `Source::current` 的結果。
  - `DisneyCatalog` 沒有實作 `Source::current`，用 trait 的預設值（空的清單）。所以一定是 `found=0`，不送任何請求。
  - REQ-DSN-041 (5) 寫明「卡片展開時的目前的集（`Source::current`）維持現狀」，所以這是預期中的空值。
- **Disney+ 的目前這一集已經讀到了，只是沒有接到集名列。**
  - `getPage` 的 `resume` 動作與 `focus`（REQ-DSN-041 (1)）放在 `Details.current_episode`。
  - 播放鍵的選集（`settle_pick`）讀它，所以 `play pick … resume=true` 選對了第 1 季第 12 集。
  - 集名列不讀它。
- `userState` 與集清單沒有對不上：`play pick` 在集清單中找到了同一集（`1a8df11b`）。
- 這不是資料錯誤，是同一頁的 2 個功能讀不同的來源。

## 2. 依據

| 項目 | 內容 | 位置 |
|---|---|---|
| 集名列 | `details_episode` 呼叫 `details_current`，沒有結果就不顯示 | `src/browse_details.rs` 495～500 行 |
| 進度行 | 影集也呼叫 `details_current` | `src/browse_details.rs` 483～491 行 |
| `details_current` | 只讀 `self.cur.get(&d.key)` 的 `Cur::Ready(Some(e))` | `src/browse_details.rs` 473～479 行 |
| 詳細頁送 `card current` | 開詳細頁時 `want_current(service, [id], "details")` | `src/browse.rs` 3391 行 |
| `found` 的算法 | `Source::current` 回的清單中有這個 id 的個數 | `src/browse.rs` 2422～2432 行 |
| `Source::current` 的預設值 | `Ok(Vec::new())` | `src/service.rs` 299～305 行 |
| Disney+ 沒有實作 | `impl Source for DisneyCatalog` 沒有 `fn current` | `src/disney_catalog.rs` 666 行起 |
| Disney+ 的目前這一集 | `current_episode(page, seasons)` 傳回 `EpisodeRef { id, season }` | `src/disney_catalog.rs` 1112～1140 行 |
| 播放鍵讀 `current_episode` | `settle_pick` 用 `d.data.current_episode` 找集，必要時先換季 | `src/browse_details.rs` 723～768 行 |
| 集的進度 | `getSeason` 之後送 1 次 `userState`，各集的 `bookmark_s` 照 REQ-DSN-041 (4) 換算 | `src/disney_catalog.rs` 773～779 行 |

- Netflix 沒有這個問題：Falcor 的 `current` 請求傳回整集的資料（`CurrentEp`：集名、季、集號、片長、書籤）。
- Disney+ 的 `current_episode` 只有 id 與季號。集名、集號、片長、書籤要從同一頁的集清單取。

## 3. 修正方向

- `details_current` 沒有 `card current` 的結果時，用詳細頁自己的資料：
  - `Details.current_episode` 的 id，對到已經載入的集清單（`d.episodes`）中的那一集。
  - 用那一集的集名、季、集號、片長、書籤組成 `CurrentEp`。
- 在 `settle_pick` 找到這一集時存下來，之後換季也不消失。
- 不加請求，不實作 Disney+ 的 `Source::current`（REQ-DSN-041 (5)）。
- 詳細資料與驗收見修正交接單 `wt/lead-build/dsn-episode-row-fix.md`。

## 4. 集清單各集的進度要不要加 log

- 要加，只加個數。現在的 `[disney] userState` 行只有 `pids` 與 `states`，看不出有幾集換算出書籤。
- 建議在同一行加 `progress=<有書籤的集數>`。不印 pid、id、秒數（REQ-MSV-061）。
- qa 可以用這個數字和網頁版集清單中有進度條的集數比對。

## 5. 不用帳號

- 根因從程式就能確定，不用 Disney 租約。
- 修正後的驗收：單元測試用假的 Disney+ 詳細頁。qa 實測在下次 Disney 租約時一起做，看集名列與進度行。
