# DEF-BILLBOARD-UNAVAILABLE（暫名）：主打片不能播放時仍顯示「播放」

- 日期：2026-12-20
- 交接單：`wt/lead-build/billboard-e100-pm-sa.md`
- 範圍：讀程式、qa 的觀察紀錄、參考實作的公開原始碼（GitHub `CastagnaIT/plugin.video.netflix`）。沒有送 Netflix 請求。只記鍵名與型別。

## 1. 結論

- **omniplay 現在沒有判斷「不能播放」的資料。**
  - 主打片只從 Pinot 取片 id（`src/catalog_pinot.rs` 494 行 `parse_billboard`：`entity.promotedEntity` 或 `unifiedEntity` 的 `videoId`）。主打區的其他欄位沒有讀。
  - 片名、簡介、背景圖來自 Falcor `videos` 請求（`src/catalog.rs` 754 行 `videos_graph`）。欄位是 `title`、`summary`、`runtime`、`bookmarkPosition`、`synopsis` 與背景圖，沒有上線狀態的欄位。
  - 所以主打區一律顯示「播放」，按了才在 manifest 階段收到 `NON_PLAYABLE_ENTITY_TYPE`（E100）。qa 的 n2、n3 都沒有送 license 請求。
- **可以判斷的欄位有 2 個來源**，這個專案都還沒有觀察過型別與值（第 2 節）：
  1. Falcor `videos.<id>.availability`：參考實作用它判斷能不能播放。
  2. Pinot 主打區的 `buttons`、`availabilityEvidence(...)`：網頁版自己的資料，只有鍵名的紀錄。
- **和 REQ-UX-071、REQ-UX-082 的關係：** REQ-UX-071 的資料來源是 Falcor 集資料請求加 `availability`（lead）。REQ-UX-082 的判斷欄位還沒有定，等 DEF-EP-UNRELEASED 的資料。建議 3 條都用 Falcor 的 `availability`，同 1 個解析函式（第 4 節）。觀察結果和這個建議不同時，lead 再決定。

## 2. 欄位的來源

### 2.1 Falcor `availability`（建議用這個）

- 參考實作在片與集的欄位清單中請求 `availability`（`resources/lib/utils/api_paths.py` 52、54、78、84 行）。這個專案的 `docs/catalog/api.md` 434、485 行也記了這個欄位名稱。
- 參考實作讀的鍵：

| 鍵（`availability` 之下） | 型別 | 參考實作的用法 |
|---|---|---|
| `$type` | 字串，`atom` | 包裝 |
| `value.isPlayable` | 布林 | `false` 時不能播放，選單不給播放（`dir_builder_items.py` 172、304 行） |
| `value.availabilityDate` | 字串 | 上線日期的顯示文字（`infolabels.py` 102～106 行） |
| `value.availabilityStartTime` | 數字，毫秒 | 上線時間，大於現在時才顯示上線日期 |

- 參考實作附的回應範例（`docs/genre_path_response.json`）只有 `{"isPlayable": true}`。還沒上線的片的形狀沒有範例 **[待觀察]**。
- 好處：
  - 不用新的請求種類。主打片已經在 `videos_graph` 的同 1 個請求中，加 1 個欄位就好。
  - 詳細頁（`details`）與集資料的請求也是 Falcor，同 1 個欄位可以共用。
- E100 的錯誤碼是 `NON_PLAYABLE_ENTITY_TYPE`，所以這部片的 `isPlayable` 很可能是 `false` **[推論]**。

### 2.2 Pinot 主打區（網頁版自己的資料）

- `docs/qa/R-UXDATA-obs.md` 90 行：`PinotSingleItemSection` 的 `entity` 是 `PinotStandardBillboardEntityTreatment`。鍵有 `promotedEntity`、`buttons`、`callouts`、`contextualArtwork`、`contextualSynopsis`、`promoVideo`、`availabilityEvidence(...)`、`loggingData`。
- 只有鍵名，沒有型別與值。網頁版可能用 `buttons` 決定主打區顯示「播放」或「提醒我」 **[推論]**。
- omniplay 的首頁第 1 頁來自 `/browse` HTML 內的 GraphQL 快取，所以已經收到這些欄位，只是沒有讀。
- 用這個來源時，按鍵和網頁版完全相同。缺點是只有主打區有，詳細頁與集清單還是要用 Falcor。

## 3. 觀察項目

### 3.1 網頁版（pm 列進 NF-OBS-NEXT 第 53 項，不播放）

主打片是不能播放的片，和可以播放的片各記 1 次：

1. 主打區顯示的鍵與文字（第 53 項原本的內容）。
2. `/browse` HTML 的 GraphQL 快取中，主打區 `entity` 的：
   - `buttons`：型別、項目數，每個項目的鍵名與 `__typename`，與按鈕種類的字串值（例如 `PLAY`、`REMIND_ME` 之類的列舉，不記 id）。
   - `availabilityEvidence(...)`：參數的鍵名，結果的鍵名與型別。
   - `callouts`：鍵名與型別。

### 3.2 omniplay 的 Falcor（triage 準備診斷 build，要 lead 核准 1 次只送目錄請求）

- 改動只在診斷 build：`videos_graph` 對主打片加 `availability` 欄位。在 stderr 印 1 行 `[diag-bb]`：`availability` 的 `$type`、`value` 的鍵名與型別、`isPlayable` 的值（布林）。
- 執行 `omniplay catalog home 1 1` 1 次。請求數和現在相同，只多 1 個欄位。
- 主打片不能播放時做最有用。可以和 3.1 同 1 天做。

## 4. 修正方向（觀察後由 lead 決定，sa 補 REQ-UX-001）

1. `src/catalog.rs`：
   - 加 1 個共用的解析函式，例如 `availability(g, v) -> Option<Availability>`。`Availability` 有 `playable: Option<bool>`、`start_ms: Option<u64>`、`date_text: Option<String>`。
   - `videos_graph` 對主打片請求 `availability`，結果放進 `Billboard`。
   - 之後 DEF-EP-UNRELEASED（REQ-UX-071）的集資料、UX-REMIND（REQ-UX-082）的詳細頁用同 1 個函式。
2. `src/browse_home.rs`：主打片 `playable == Some(false)` 時，主打區的鍵照 sa 依第 53 項寫的 REQ（例如「提醒我」與「更多資訊」，沒有「播放」）。`None`（服務沒有給）時照現在顯示「播放」。
3. 單元測試：
   - `availability` 是 `atom`，`isPlayable` 是 `false`：`playable` 是 `Some(false)`。
   - 沒有這個鍵、`sentinel`、`error`：`None`，主打區照現在。
4. 驗收：假資料的主打片加 `isPlayable: false`，主打區沒有「播放」。qa 在主打片不能播放的那天實測 1 次。

## 5. 不改的部分

- 直接播放的流程（DEF-PLAY-OPENS-DETAIL）不改。E100 時照現在顯示錯誤並回首頁。
- log 的字樣 `billboard play dropped`（卡片 ▶ 也印這行）由下一個改 `src/browse_home.rs` 的任務處理（交接單「另 1 點」）。
