# Y-ADS-OBS13：網頁遇到 `SLOT_TYPE_ABOVE_FEED` 時怎麼做（#864，決定 243）

- 日期：2026-12-26，15:08～15:16。
- 瀏覽器：9337（已登入，lead 開）。少宣告（webm、vp9、opus）與分頁焦點照 OBS8。
- 影片：`ykSHce1y3xQ`，用 `&t=190s` 開始，播到正片 215 s。4 次載入，每次之間隔 90 s 以上。沒有跳過廣告，沒有按廣告的按鈕。
- 方法：同 OBS12（CDP `Network` 記錄 `ad_break` 與 SABR，頁面記錄 `<video>` 事件與 `ad-showing`）。另外每秒數 1 次頁面上名稱含 `ad`、`companion` 的元素。
- 注意：這 4 次播放會改變帳號的觀看位置與紀錄。

## 結論

1. 4 次載入中，204500 的回應都只有預測（`playerAds` 裡是 `adPlacementRenderer` 加 `clientForecastingAdRenderer`），沒有 `adSlots`。omniplay 在 #864 驗收收到的那種回應（只有 ABOVE_FEED 與 IN_PLAYER），這次網頁沒有收到。
2. 第 1 次在 113566 的回應裡有 `SLOT_TYPE_ABOVE_FEED`。同一個回應還有 1 個 `SLOT_TYPE_PLAYER_BYTES`，裡面有 `instreamVideoAdRenderer`。網頁播了這則影片廣告，之後正片從 190027 接著播。
3. 這個 ABOVE_FEED 項目的 renderer 是頁面橫幅的元件（`topBannerImageTextIconButtonedLayoutViewModel` 等），沒有影片的 renderer。影片廣告來自 PLAYER_BYTES 項目。
4. 頁面上的廣告元素在每次載入後 3～4 s 出現，之後到 215 s 都沒有變化。204500 前後沒有出現新的版位。
5. 「只有 ABOVE_FEED、沒有影片廣告」時網頁會不會暫停，這次沒有遇到，不能直接確認。第 2 點的結果和 lead 的判斷一致：ABOVE_FEED 是頁面的版位，播放器播的是 PLAYER_BYTES 的影片。

## 載入一覽

時間從 `Page.navigate` 算起，單位 ms。

| 次 | 開始位置 | 113566 的回應 | 204500 的回應 | 廣告 | 正片到 215 s |
|---|---|---|---|---|---|
| 1 | 190006 | 1624 送出，2044 回應，200，`adSlots` 4 個 | 29526 送出，29621 回應，200，只有預測 | 2036～24815 播 1 則，之後從 190027 接著播 | 是，204500 沒有暫停 |
| 2 | 190010 | 1422，1573，200，只有預測 | 6311，6406，200，只有預測 | 無 | 是，沒有暫停 |
| 3 | 190008 | 1182，1534，200，只有預測 | 6061，6346，200，只有預測 | 無 | 是，沒有暫停 |
| 4 | 190009 | 1079，1389，200，只有預測 | 5906，6217，200，只有預測 | 無 | 是，沒有暫停 |

- 從 190 s 開始時，網頁在載入時就送 113566（已經過了）的 `ad_break`，和 #864 的「往後跳過位置時廣告照樣播」相同。
- 4 次都沒有 `/youtubei/v1/player` 請求。

## 第 1 次 113566 的回應

- 最上層的鍵：`responseContext`、`adThrottled`、`trackingParams`、`adSlots`。

| 項目 | `slotType` | trigger | renderer |
|---|---|---|---|
| 1 | `SLOT_TYPE_PLAYER_BYTES` | `SLOT_TRIGGER_EVENT_CONTENT_OFFSET` | `adSlotRenderer`、`playerBytesAdLayoutRenderer`、`playerBytesSequentialLayoutRenderer`、`instreamVideoAdRenderer`、`adActionInterstitialRenderer` |
| 2 | `SLOT_TYPE_ABOVE_FEED` | `SLOT_TRIGGER_EVENT_LAYOUT_ID_ENTERED` | `adSlotRenderer`、`aboveFeedAdLayoutRenderer`、`aboutThisAdRenderer`、`topBannerImageTextIconButtonedLayoutViewModel`、`adAvatarLockupViewModel`、`adAvatarViewModel`、`adBadgeViewModel`、`adButtonViewModel`、`adDetailsLineViewModel`、`adImageViewModel`、`buttonViewModel` |
| 3 | `SLOT_TYPE_IN_PLAYER` | `SLOT_TRIGGER_EVENT_LAYOUT_ID_ENTERED` | `inPlayerAdLayoutRenderer`、`videoInterstitialButtonedCenteredLayoutRenderer`、`skipAdButtonViewModel`、`timedPieCountdownViewModel`、`countdownViewModel` 等 15 個 |
| 4 | `SLOT_TYPE_IN_PLAYER` | `SLOT_TRIGGER_EVENT_LAYOUT_ID_ENTERED` | `inPlayerAdLayoutRenderer`、`playerOverlayLayoutRenderer`、`skipAdButtonViewModel`、`skipAdViewModel`、`adDurationRemainingRenderer` 等 17 個 |

- 項目 1 的 `player_response` 有廣告的 config（解碼後 `ce16c5c4`）。
- SABR：正片請求（`640ee1f4`，`playerTimeMs` 190000）→ 廣告請求（`ce16c5c4`，0）→ 正片請求（190000）→ 廣告播完後正片請求（190019）。順序和 OBS12 相同。

## 頁面上的版位

- 每次載入後 3～4 s 出現：`ytd-player-legacy-desktop-watch-ads-renderer`、`ytd-companion-slot-renderer`、`ytd-companion-legal-text-renderer`、`ytd-ads-engagement-panel-content-renderer`，各 1 個。
- 第 1～3 次另有 `ytd-ad-slot-renderer` 與 `ytd-in-feed-ad-layout-renderer`（側欄的動態區廣告）。
- 第 1 次另有 `ad-avatar-lockup-view-model` 與 `ad-avatar-view-model`，和 ABOVE_FEED 項目的 renderer 名稱對應。
- 4 次在這之後到 215 s 都沒有變化。

## 記錄規則

- 照決定 204。只記鍵名、renderer 名稱、`slotType`、trigger、數量、狀態碼、時間、`playerTimeMs`、SHA-256 前 8 碼。
- 沒有記 cookie、token、`visitorData`、header 的值。沒有截圖，沒有存影音資料。沒有跳過廣告。
- 頁面一直在 `www.youtube.com`。
