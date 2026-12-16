# DEF-DSN-EPNUM：Disney+ 的集數都是 0

- 日期：2026-12-17
- 交接單：`wt/lead-build/triage-dsn-epnum.md`
- 範圍：只查程式、測試資料與公開的參考程式。沒有送 Disney+ 的請求，沒有讀登入資料。

## 1. 結論

- **直接原因：** `src/disney_catalog.rs` 680 行只讀 `visuals.episodeNumber`，而且只接受 JSON 數字（`num_u32` 用 `as_u64`）。這部影集的回應中，這個欄位不存在、名稱不同，或是字串。3 種情況都變成 0。
- **欄位的實際名稱與型別：[不確定]** 專案中沒有任何一筆真實的 `getSeason` 回應。`tests/fixtures/disney/season_*.json` 是 D1-CATALOG 照 SG 的程式自己寫的假資料（4a4ec11），不能當證據。這一點要用第 5 節的修正中的 log 行確認。
- **季數「正常」的原因和交接單的推測不同：** 詳細頁顯示的季數不是集的 `visuals.seasonNumber`。它來自 `parse_seasons`（850 行），用季名 `visuals.name` 的第 1 個數字。所以季數正常，不能證明集的 `visuals` 有 `seasonNumber`。集的 `season` 也可能是 0（第 3 節）。
- **影響只在顯示**：換下一集、進度回報、`play_next` 都不用集數（第 3 節）。
- 可以修：第 5 節。修正讀多個候選欄位，讀不到時用集在清單中的位置，並記 1 行欄位名稱。

## 2. 第 1 項：集數的欄位

| 來源 | 讀的欄位 | 說明 |
|---|---|---|
| omniplay `episodes`（680 行） | `visuals.episodeNumber`，只接受數字 | 讀不到時是 0 |
| SG `plugin.py` 389 行（`_parse_episode`） | `data['visuals'].get('episodeNumber')` | 用 `.get`，沒有時是 None。Kodi 接受字串，所以字串也不會出錯 |
| 舊的 Disney+ 內容 API（公開的第三方程式） | `episodeSequenceNumber`、`seasonSequenceNumber` | 不是 explore API。explore 是否也有這 2 個欄位：**[不確定]** |

- SG 用同一個欄位名稱。所以名稱可能正確，問題在型別（例如字串 `"1"`）或這部影集沒有這個欄位。**[不確定]**
- 同一個 `visuals` 的 `episodeTitle`（集名）與 `durationMs`（長度）讀到了。所以路徑 `items[].visuals` 正確。

## 3. 第 3 項：影響範圍

用 `Episode.number` 的地方：

| 位置 | 用途 | 集數是 0 的結果 |
|---|---|---|
| `src/browse_details.rs` 366 行 | 集清單左邊的數字 | 顯示 0（使用者回報） |
| `src/browse_details.rs` 105、153、161 行 | 播放鍵文字「播放 第 X 季第 Y 集」 | 「第 0 集」（使用者回報）。季數用 `Season.number`，正常 |
| `src/browse_details.rs` 172 行 | log `play pick ... episode=` | 記 0 |
| `src/browse.rs` 2354、2378 行 | 控制列與換集畫面的「第 X 季第 Y 集」 | 第 0 集。季數用集的 `season`，也可能是第 0 季 |
| `src/player_next.rs` 321、371、484 行 | 播放中的集清單、log | 顯示 0 |

不受影響的地方：

- **下一集的判定：** `player_next` 用清單位置（`NextPick::Episode(self.current + 1)`，69 行），不用集數。
- **下一季：** `NextPick::NextSeason` 用 `Season.number`，第 1 集寫死 1（`browse.rs` 2360 行）。
- **進度回報：** `src/disney_play.rs` 用 `deeplinkId` 與 `infoBlock`，不用集數。
- **Netflix：** 不經過這段程式。

## 4. 第 2 項：沒有集數欄位時的替代值

- 集在清單中的位置：`offset + 在本頁的序號 + 1`。`getSeason` 回應依集的順序排列。omniplay 換集已經依靠這個順序。
- 限制：季中有缺集或特別篇時，位置和服務的集數不同。這只影響顯示，不影響要播的集。
- 序號用原始 `items` 的序號，不用 `filter_map` 之後的序號。這樣略過 1 個項目時，後面的集數不會往前移。
- 不用集名的數字。集名可能不含數字，或含其他數字。
- 集的季數讀不到時，用 `season.visuals.name` 的第 1 個數字。這和 `parse_seasons` 的規則相同。

## 5. 修正交接單：DEF-DSN-EPNUM

**Background:** 第 1 到 4 節。Disney+ 集清單的集數讀不到時變成 0。真實的欄位名稱與型別不確定。

**Scope:** `src/disney_catalog.rs`（`episodes`、`num_u32` 與測試）、`tests/fixtures/disney/`（新增假回應）。

**Steps:**

1. 新增讀數字的函式。它接受 JSON 數字，也接受只有數字的字串（例如 `"3"`）。其他型別回傳 None。
2. 集數依序讀下面的欄位，用第 1 個讀到的值：
   1. `visuals.episodeNumber`
   2. `visuals.episodeSequenceNumber`
   3. 項目本身的 `episodeSequenceNumber`
3. 都讀不到時，用 `from + 原始 items 的序號 + 1`。
4. 季數照同樣的方式讀 `visuals.seasonNumber`、`visuals.seasonSequenceNumber`、項目本身的 `seasonSequenceNumber`。都讀不到時，用 `season.visuals.name` 的第 1 個數字（`first_number`）。再讀不到時才是 0。
5. 1 個 `getSeason` 回應中有集用了第 3 步的位置時，記 1 行：
   `[disney] getSeason: episode number by position (<n>/<總數>), visuals keys: <名稱清單>`
   - 名稱清單：取第 1 個用位置的集，列出它 `visuals` 中的欄位名稱。依字母排序，用逗號分開。
   - 只記名稱，不記值。名稱是 API 的結構，不是帳號資料。
   - 讀到的欄位是字串時，另記 1 行 `[disney] getSeason: episode number is a string`。同一個程序只記 1 次。
6. 不改 `Episode` 的結構，不改其他檔。

**Acceptance Criteria:**

1. `cargo test`，用假回應：
   - `visuals.episodeNumber` 是數字：照舊（現有的測試不變）。
   - `visuals.episodeNumber` 是字串 `"2"`：集數 2。
   - 只有 `episodeSequenceNumber`：集數等於它。
   - 沒有任何集數欄位，`offset` 是 3：3 集的集數是 4、5、6。log 有 `episode number by position (3/3)`，而且欄位清單中沒有任何值。
   - 第 2 個項目沒有 `deeplinkId`（略過），沒有集數欄位：第 3 個項目的集數仍是 3。
   - 沒有季數欄位，季名是 `Season 2`：季數 2。
2. qa 帳號實測（不播放，不用租約）：開使用者回報的影集詳細頁。
   - 集清單是 1、2、3、4。播放鍵是「播放 第 1 季第 1 集」。
   - 記下 log 有沒有 `episode number by position` 行。有：把欄位清單寫進 qa 報告，triage 依它更新 `docs/disney/research.md` 404 行。沒有：記下是否有 `is a string` 行。
3. qa 帳號實測：另開 1 部原本集數正常的 Disney+ 影集，集數不變。

**一行試播：**

```
cargo test --release --lib disney_catalog
```

## 6. 參考

- SG：`slyguy.disney.plus` 0.20.34（`docs/disney/research.md` 第 15 行的 commit），`resources/lib/plugin.py` 380 到 397 行。
- 舊內容 API 的欄位名稱：公開的第三方 Disney+ 程式（`episodeSequenceNumber`、`seasonSequenceNumber`）。只用來列候選名稱。
