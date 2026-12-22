# Disney+ 目錄的假回應（D1-CATALOG）

這些檔案是手寫的假回應，給 `src/disney_catalog.rs` 的單元測試用。

- 結構依 `docs/disney/research.md` 第 6.2 節的回應路徑。
- 片名、id、圖片 id 都是假值。
- 沒有真實回應，沒有 token，沒有帳號資料。

| 檔案 | 對應的請求 |
|---|---|
| `deeplink_home.json` | `getDeeplink`（`refId=home`） |
| `page_home.json` | `getPage`（首頁） |
| `set_trending_0.json`、`set_trending_3.json` | `getSet`（`offset` 0 與 3） |
| `set_continue_watching.json`、`set_empty.json` | `getSet`（繼續觀看） |
| `page_movie.json`、`page_series.json` | `getPage`（`entity-<id>`） |
| `season_1_0.json`、`season_1_3.json`、`season_2_0.json` | `getSeason`（`offset` 0 與 3） |
| `season_3_0.json` | `getSeason`。集數是字串、`episodeSequenceNumber`、布林值（DEF-DSN-EPNUM） |
| `season_4_3.json` | `getSeason`（`offset` 3）。沒有集數與季數欄位，季名是 `Season 2`（DEF-DSN-EPNUM） |
| `season_5_0.json` | `getSeason`。沒有集數欄位，第 2 個項目沒有 id（DEF-DSN-EPNUM） |
| `search.json`、`search_empty.json` | `search` |
| `user_state.json` | `POST userState`（集的進度，REQ-DSN-041）。`entityStates` 以 pid 為 key，結構照 `docs/qa/NF-OBS-DSN-1221.md` 第 28 項 O3。pid 是假值 |
| `error.json` | 有 `errors` 的回應 |

## 推測的欄位（DEF-DSN-EPNUM）

`season_3_0.json`、`season_4_3.json`、`season_5_0.json` 的下列內容是推測，不是真實回應。

- `visuals.episodeSequenceNumber`、`visuals.seasonSequenceNumber`、項目本身的 `episodeSequenceNumber` 與 `seasonSequenceNumber`：[不確定] 來源是舊內容 API 的欄位名稱（`docs/triage/DEF-DSN-EPNUM.md` 第 6 節）。新的 explore API 是否送出這些欄位，不確定。
- 字串型別的 `episodeNumber`、`seasonNumber`（`season_3_0.json`）：[不確定] 推測的型別。
- 沒有任何集數與季數欄位的項目（`season_4_3.json`、`season_5_0.json`）：[不確定] 推測的結構。
- 真實的欄位名稱與型別，由 qa 在合併後用帳號實測確認（triage 第 5 節驗收 2、3）。
- 限制：`episode_number_fields` 測試斷言 `is a string` 只記 1 次。這個 log 是每個程序只記 1 次，所以前提是只有這個測試讀到字串集數。新增讀字串集數的測試時，要一起改這個斷言。

## 播放分派（M3）

`src/bin/omniplay/commands/browse.rs` 的 `disney_opener` 測試用。

| 檔案 | 用途 |
|---|---|
| `play_login_page.html` | 公開登入頁（假的 client id 與 API key） |
| `play_master.m3u8`、`play_video.m3u8` | `mediaPayload` 給的 master playlist 與影片 playlist，不送請求 |

## 設定檔（D1-PROFILE）

`src/disney_catalog.rs` 的設定檔測試用。id、名稱、token 都是假值。

| 檔案 | 對應的請求 |
|---|---|
| `profile_list.json` | `EntitledGraphMeQuery`（`me.account.profiles`、`activeProfile`）。有 PIN 1 個、兒童 1 個、沒有 id 1 個、沒有 `attributes` 1 個 |
| `profile_switch.json` | `switchProfile` 成功（`extensions.sdk.token` 有新的 token） |
| `profile_switch_no_token.json` | `switchProfile` 成功，但沒有新的 token |
| `profile_pin_invalid.json` | `switchProfile` 的 PIN 錯誤（`account.profile.pin.invalid`） |
| `profile_me_adult.json` | `EntitledGraphMeQuery`，目前的設定檔是一般設定檔，`activeSession.preferredMaturityRating.impliedMaturityRating` 是 1450（TD-DSN-KIDS） |
| `profile_me_kids.json` | `EntitledGraphMeQuery`，目前的設定檔是兒童設定檔（`kidsModeEnabled` 是 true），分級是 1050（TD-DSN-KIDS） |

## 頂端列的頁面（UX-NAV-DSN）

`src/disney_catalog.rs` 的頁面測試用。id、片名、圖片 id 都是假值。

| 檔案 | 對應的請求 |
|---|---|
| `deeplink_series.json`、`deeplink_movies.json`、`deeplink_watchlist.json` | `getDeeplink`（`refId` 是 `series`、`movies`、`watchlist`） |
| `page_shows.json` | `getPage`（節目頁）。有主打排 1 排、空的排 1 排、還有下一頁的排 1 排 |
| `page_movies.json` | `getPage`（電影頁）。有品牌排 1 排 |
| `page_watchlist.json`、`page_watchlist_empty.json` | `getPage`（片單頁）。片單有 3 部片，或是空的 |
| `set_series_popular_2.json` | `getSet`（節目頁的排，`offset` 2） |

## 進度回報的識別欄位（DEF-DSN-PROGRESS-400）

`src/disney_play.rs` 的進度測試用。id、`infoBlock`、片名都是假值。`play_sdk_config.json` 另有 `getUserState` 端點。

| 檔案 | 對應的請求 |
|---|---|
| `play_deeplink_ids.json` | `getDeeplink`。播放動作有 `deeplinkId`、`internalTitle`、`personalization.pid`、`options[].infoBlock` |
| `play_media_payload_qoe.json` | `mediaPayload`。有 `tracking.qoe.playbackInfoBlock` 與 `pboVersion` |
| `play_subscriptions.json` | `SubscriptionQuery`。2 個訂閱，第 2 個的 `isEntitled` 是 true |
| `play_user_state.json` | `getUserState`。`entityStates` 有 1 部片的 `progress` |
