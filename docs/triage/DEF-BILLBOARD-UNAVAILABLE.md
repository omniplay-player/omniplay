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

## 6. 2026-12-20：診斷結果與修正交接單

觀察：`docs/qa/DEF-BILLBOARD-UNAVAILABLE.md`（3d93473d）。方向：lead `wt/lead-build/billboard-fix-triage.md`。REQ：REQ-UX-001（a2ebea44）。

### 6.1 結果的判讀

- **第 1 節的根因要改。** 這天的主打片不是「還沒上線」，是「季」。
  - Pinot 主打區的 `promotedEntity` 是 `object<Season>`。`buttons[0].onPress` 是 `PinotEntityPlaybackAction`（播放），`buttons[1].onPress` 是 `PinotNavigateToDisplayPageAction`（更多資訊）。
  - `parse_billboard` 接受 `Season`（`src/catalog_pinot.rs` 80 行 `VIDEO_KINDS` 有 `Season`），取它的 `videoId` 當主打片。
  - 選片畫面只把 `Kind::Show` 當影集，其他種類都當電影（`src/browse.rs` `open_details` 的 `show = t.kind == Kind::Show`）。所以季的 id 照電影播放，服務回 `NON_PLAYABLE_ENTITY_TYPE`。
  - 搜尋已經有同樣的規則：`Season`、`Episode`、`Supplemental` 只在 Falcor 說是電影或影集時保留（`src/catalog_gql.rs` `keep_titles`）。主打區沒有這個規則。
- **Falcor `availability` 的形狀已確認：** `$type` 是 `atom`，`value` 的鍵是 `isPlayable:bool`、`unplayableCause:null`。可以播放的片沒有 `availabilityDate`。季的 id 的 `isPlayable` 是 `true`。
- **還沒確認的 3 點**（交 6.3 的診斷 2）：
  1. Pinot 的 `Season` 物件上有沒有影集的參照，鍵名是什麼。
  2. 季的 id 在 Falcor `summary` 中有哪些鍵（有沒有影集 id）。
  3. 還沒上線的電影 82087525（網頁版主打區看過）：`isPlayable` 是不是 `false`，`unplayableCause` 是什麼。

### 6.2 修正交接單（交 lead 派工，2 部分同 1 個 swe 任務）

**Scope：**

- `src/catalog_pinot.rs`：`parse_billboard`。
- `src/catalog.rs`：`Billboard`、`videos_graph`、`availability` 解析、單元測試。
- `src/browse_home.rs`：主打區的鍵。
- `src/browse.rs`：假資料的主打片欄位。
- `tests/fixtures/browse/`：2 組假資料。

**第 1 部分：季 → 影集**

1. `parse_billboard` 回傳主打片的 id 與它的 Pinot 種類（`Movie`、`Show`、`Season`、其他）。
2. 種類是 `Season`（或 `Episode`、`Supplemental`）時，換成所屬影集的 id。方法依 6.3 的結果，照下面的順序選 1 個：
   - (a) Pinot `Season` 物件有影集的參照：用它的 `videoId`。不加請求。
   - (b) Falcor 季的 `summary` 有影集的 id：在既有的 `videos_graph` 請求中讀出。不加請求。
   - (c) 都沒有：這次不顯示主打區（REQ-UX-001「服務沒有主打資料時，首頁從第 1 排開始」）。log 印 1 行 `[catalog] billboard: skipped kind=season`，不印 id 與片名。
3. 換成影集後，`Billboard.item` 是這部影集（`Kind::Show`）。主打區「播放」走現在的直接播放流程（`open_then_play`），照 REQ-UX-011 選集。「更多資訊」開這部影集的詳細頁。
4. 換不到影集時，不可以把季的 id 交給播放流程。

**第 2 部分：還沒上線的主打片**

1. 判斷用 Falcor `availability.isPlayable`，不用 Pinot `buttons`。理由：
   - Pinot 的路徑與 `loco` 的備用路徑都有 Falcor，`buttons` 只在 Pinot 有。
   - 詳細頁與集清單也是 Falcor。REQ-UX-071（集）、REQ-UX-082（提醒我）可以用同 1 個解析函式。
   - 季的 id 的 `isPlayable` 是 `true`。判斷時只看第 1 部分換好的 id（影集或電影），所以不會因為季而誤判。季本身照第 1 部分處理。
   - 條件：6.3 確認還沒上線的片是 `isPlayable: false`。不是時改用 Pinot：`buttons` 中沒有 `onPress` 是 `PinotEntityPlaybackAction` 的鍵，就當成不能播放。
2. `src/catalog.rs` 加共用的解析：`fn availability(g: &Value, v: &Value) -> Option<Availability>`，`Availability { playable: bool, cause: Option<String> }`。沒有這個鍵、`sentinel`、`error`、`isPlayable` 不是布林：`None`。
3. `videos_graph` 對主打片請求 `availability`（同 1 個請求，多 1 個欄位），結果放進 `Billboard.playable: Option<bool>`。
4. `src/browse_home.rs`：`playable == Some(false)` 時，主打區只有「更多資訊」，焦點與 `Enter` 也只在這個鍵。`None` 或 `Some(true)`：照現在。「提醒我」等 UX-REMIND 合併後照 REQ-UX-082 加，本任務不做。

**驗收：**

- 單元測試（`cargo test --release --lib catalog::tests`、`browse::tests`）：
  - Pinot 的主打區是 `Season` 且有影集參照：`Billboard.item` 是影集的 id，`Kind::Show`。
  - `Season` 且換不到影集：沒有主打區，log 有 `billboard: skipped kind=season`。
  - `availability` 是 `atom` 且 `isPlayable: false`：`playable == Some(false)`。沒有鍵、`sentinel`、`error`：`None`。
  - 主打區 `playable == Some(false)`：鍵只有「更多資訊」，`Enter` 開詳細頁，沒有 `play request`。
- `tools/headless.sh` 加 `browse --fake`，照 REQ-UX-001 的驗收：主打片是假影集第 2 季、主打片是還沒上線的假電影，各 1 次。
- qa 的 Netflix 實測照 REQ-UX-001（主打片是季時點「播放」，log 沒有 `NON_PLAYABLE_ENTITY_TYPE`）。

### 6.3 診斷 2（要 lead 核准，只送目錄請求，不播放）

- 執行檔已 build：基底 main `2339b60c`，改動只在 triage 的 scratchpad，沒有 commit。`cargo test --release --lib catalog` 160 個通過。
- 印的內容（`[diag-bb2]`，只有鍵名、型別、`summary.type`、`isPlayable` 與大寫列舉值的 `unplayableCause`，沒有片名與簡介）：
  - Pinot：`promotedEntity` 的鍵與型別，與它連到的物件的鍵。用來找影集參照。
  - Pinot：每個按鈕 `onPress` 的鍵，與它連到的物件的鍵。
  - Falcor：主打片與第 1 排 1 部片的 `summary` 的鍵與 `availability`。
  - `catalog details` 3 個 id：80031789（12-20 的主打季）、82087525（網頁版主打區看過的還沒上線電影）、81167119（影集，對照組）。詳細資料的請求多讀 `availability`。
- 請求數：`/browse` 4 次（每個指令讀 1 次）、Falcor `videos` 1 次、`details` 3 次。
- 主打區每次讀首頁都可能不同（qa：11 次中 3 次有）。沒有主打區時，Pinot 的部分沒有輸出，`details 80031789` 仍可以回答第 2 點。
- qa 的步驟寫在 `wt/lead-build/billboard-diag2-qa.md`。

## 7. 2026-12-20：診斷 2 的結果與交接單的定案

觀察：`docs/qa/DEF-BILLBOARD-UNAVAILABLE.md` 的「診斷 2」（665d2c01）。3 次執行都沒有主打區，`details` 3 次的結果相同。

| id | `summary.type` | `summary` 的鍵 | `isPlayable` | `unplayableCause` |
|---|---|---|---|---|
| 80031789（12-20 的主打季） | `season` | `id`、`isOriginal`、`length`、`liveEvent`、`type`、`unifiedEntityId` | `true` | `null` |
| 82087525（網頁版主打區是「提醒我」的電影） | `movie` | `id`、`isOriginal`、`liveEvent`、`type`、`unifiedEntityId` | `false` | `NOT_AVAILABLE_FOR_ED` |
| 81167119（影集，對照組） | `show` | 同 82087525 | `true` | `null` |

### 7.1 判讀

- 6.1 第 2 點：Falcor 季的 `summary` **沒有**影集 id。6.2 的方法 (b) 不能用。
- 6.1 第 1 點：主打區沒有出現，Pinot `Season` 物件的鍵**還不知道**。
- 6.1 第 3 點：還沒上線的電影是 `isPlayable: false`。6.2 第 2 部分的條件成立，用 Falcor `availability.isPlayable`。

### 7.2 交接單的定案（取代 6.2 第 1 部分第 2 步）

1. Pinot 主打區的 `promotedEntity` 是 `Season`（或 `Episode`、`Supplemental`）時，找影集的連結：
   - 在這個物件的欄位中，找 `__typename` 是 `Show` 的連結（`__ref` 或內嵌物件），取它的 `videoId`。
   - 不寫死鍵名。鍵名不知道，用型別找比猜鍵名可靠。
   - 找到 1 個：用它當主打片。log 印 `[catalog] billboard: season mapped to show`，不印 id 與片名。
   - 找不到或找到 2 個以上：不顯示主打區（方法 (c)）。log 印 `[catalog] billboard: skipped kind=<種類> keys=<這個物件的鍵名，依字母排序>`。鍵名不是內容，下次遇到季的主打區時，可以從這行決定要不要改。
2. 不加請求，不加請求種類。
3. 第 2 部分照 6.2：`isPlayable == false` 時主打區只有「更多資訊」。`unplayableCause` 放進 `Availability.cause`，log 只印這個大寫列舉值。

**單元測試的補充：**

- `Season` 物件有 1 個欄位連到 `Show`（`__ref` 與內嵌各 1 個測試）：主打片是這部影集。
- `Season` 物件沒有連到 `Show`：沒有主打區，log 有 `skipped kind=Season keys=`。
- `availability` 是 `{"$type":"atom","value":{"isPlayable":false,"unplayableCause":"NOT_AVAILABLE_FOR_ED"}}`：`playable == Some(false)`，`cause == Some("NOT_AVAILABLE_FOR_ED")`。

**qa 的實測：** 主打區是季時才能驗證（REQ-UX-001 已寫「主打片不是季時記為不能驗證」）。遇到時看 log：

- 有 `season mapped to show`：點「播放」，log 沒有 `NON_PLAYABLE_ENTITY_TYPE`。
- 有 `skipped kind=Season`：沒有主打區。記下 `keys=` 交 triage。
