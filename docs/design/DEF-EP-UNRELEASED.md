# DEF-EP-UNRELEASED：還沒上線的集，集清單改用 GraphQL

規格正本：REQ-UX-071（`docs/requirements/ux-flow.md`）。請求的觀察：`docs/qa/NF-OBS-LINKS.md` E 節。決定：lead 決定 157 第 2 點、159、163 第 1 點。

## 1. 請求

| 用途 | operationName | persistedQuery | `variables` |
|---|---|---|---|
| 季清單 | `PreviewModalEpisodeSelector` | `dbc3b274-d4f9-4811-aaf1-d082d3b936f2`，version 102 | `showId`（數字）、`seasonCount`（數字） |
| 1 季的集 | `PreviewModalEpisodeSelectorSeasonEpisodes` | `e2e58ffc-c4f1-47be-b7ab-2a9ae631d235`，version 102 | `seasonId`（數字）、`count`（30）、`enableEntityCapabilityStates`（false）、`provideCanonicalEntityView`（true）、`includeEntitlementLock`（true）、`opaqueImageFormat`、`artworkContext`（`{}`） |

- 程式在 `src/catalog.rs`：`seasons_body`、`episodes_body`、`parse_seasons`、`parse_season_episodes`、`Catalog::seasons`、`Catalog::episodes`。送法與 `DetailModal` 相同（`Catalog::persisted`）。
- `seasonCount`：用快取的 `Details::season_count`。沒有快取時送 50（大於任何影集的季數，請求只列出存在的季）。
- `opaqueImageFormat` 送 `JPG`，不是網頁版的 `WEBP`。縮圖解碼器沒有 WEBP（和 `VideoDetailsModalSimilars` 相同，lead 的選項 B）。鍵與值的型別和網頁版相同。
- 快取：季清單依影集 id，集清單依（季 id，起點）。同一季在詳細頁開著時只送 1 次。

## 2. 欄位對照

| `Episode` 欄位 | GraphQL 節點 `data.videos[0].episodes.edges[].node` |
|---|---|
| `id` | `videoId` |
| `number` | `number` |
| `season` | `data.videos[0].number` |
| `title` | `title` |
| `runtime_s` | `runtimeSec`（大於 0 才用） |
| `bookmark_s` | `bookmark.position`（`null` 是沒有） |
| `still` | `artwork.url`、`width`、`height`（要 `https://`） |
| `synopsis` | `contextualSynopsis.text` |
| `unreleased` | `isAvailable` 與 `isPlayable` 不是 2 個都 `true`。缺少的值當成 `true` |
| `avail_text` | `availabilityDateMessaging`，只在還沒上線時讀。文字就用它。物件時取 `text`、`message`、`messaging`、`value`、`label` 的字串，再沒有就取第 1 個字串 |

- 回應沒有 `creditsOffset` 與片頭位置：`credits_offset_s` 與 `intro_s` 是 `None`。Falcor 的路徑才有這 2 個值。影響見 PR 說明。
- 季：`seasons.edges[].node` 的 `videoId`、`title`（季名，第 1 個數字是季序號，沒有數字用位置）、`episodes.totalCount`。

## 3. Falcor 退路

- `PreviewModalEpisodeSelectorSeasonEpisodes` 的 `pageInfo.hasNextPage` 是 `true`（1 季超過 30 集）：這一季改用 `Catalog::episodes_falcor`（原本的 `pathEvaluator` 路徑，每頁 `PAGE` 集），從 0 起讀。log 印 `[catalog] episodes season=<季 id> fallback=falcor`。後面的頁（`from` 大於 0）也走 Falcor。
- Falcor 的集沒有上線狀態：`unreleased` 是 `false`。
- GraphQL 請求失敗、回應有 `errors` 或格式不對：照一般錯誤處理（詳細頁的集清單顯示錯誤與重試）。不自動改走 Falcor。
- 季清單沒有退路。Falcor 的 `seasonList` 程式已刪除。

## 4. 畫面與行為

- 列表：還沒上線的集照樣列出，順序不變。列、縮圖、文字的顏色與透明度和其他集相同。長度的位置寫 `avail_text`，沒有時寫「即將上線」（`UNRELEASED_TEXT`）。字級與顏色和長度相同。沒有簡介，沒有進度條。
- 焦點可以停在這一集，游標與滑鼠停留的外觀照其他集。
- 點選或 `Enter`（`Model::request_play`）：不開始播放，不改焦點。log `[browse] episode unavailable id=<集 id>`。
- 右鍵與選單鍵：`draw_details` 不回報 `drag.right` 與 `drag.focus`，選單不開（REQ-UX-075 (3)）。
- 每讀完 1 季：log `[browse] episodes season=<季 id> unavailable=<數量>`（`Model::episodes_done`）。
- 播放鍵（`pick_episode`）：不選還沒上線的集。指到這種集時，改成最後 1 集可以播放的集。最後 1 集可以播放的集已看完，而後面的集還沒上線時，重播它（從 0），不跳下一季。全部都沒上線：沒有播放鍵的集。
- 播放畫面（`player_next`）：選集面板照樣列出，長度的位置寫上線文字。點選或按 `Enter` 還沒上線的集，不換集，面板不關，log 印 `panel pick episode=<N> ... (not out yet; no change)`。下一集還沒上線時，`Episodes::next()` 回 `None`：沒有片尾的下一集按鈕與倒數，控制列沒有「下一集」，`N` 不做事，播完照最後一集處理。
- 下一季的第 1 集還沒上線：載入後 `request_play` 擋下，log `episode unavailable`。
- 假資料（`tests/fixtures/browse/titles-ux-unreleased.json`）：集可以有 `"unreleased": true` 與 `"availability_text"`。沒有這 2 個鍵的集可以播放。
- Disney+：沒有上線狀態，`unreleased` 是 `false`，照現狀。

## 5. 測試

- `catalog.rs`：2 個請求的 `variables` 鍵、persistedQuery、依季快取、`hasNextPage` 的退路、回應的解析。
- `browse_details.rs`：`pick_skips_unreleased`、`unreleased_episodes_page`（假資料 6 集）、`no_availability_fields_all_playable`。
- `player_next.rs`：`unreleased_next_is_last`。
