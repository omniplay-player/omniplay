# Y-ADS-MIDROLL 驗收（#864，PR #955）

- 版本：main 57dfbc13（release build，由 git archive 建置）。
- 日期：2026-12-26。
- 結論：第 1 項 PASS。第 2 項 FAIL：已登入 6 次載入都沒有播到片中廣告。6 次都在 204500 收到 `stop`，原因是回應裡有 `SLOT_TYPE_ABOVE_FEED` 的項目，播放器判定「不認得」。第 3 項（未登入）2 個位置都是 `play_on`，照規定不算 FAIL。

## 播放前的觀看位置

- 用選片畫面搜尋 `ykSHce1y3xQ`，開詳細頁後按播放。log 是 `youtube play request start=0`，1 s 內離開。
- 搜尋結果的卡片沒有帶觀看位置，所以這個值不代表帳號的位置。
- 已知最後的位置：Y-ADS-OBS12 第 2 輪第 2 次（12:27），網頁的正片播到 127332 ms。

## 第 1 項：決定 222 播放檢查

指令：`yt-play aqz-KE-bpKQ 20`。

| 狀態 | 結束碼 | 畫面 | part 46 |
|---|---|---|---|
| 已登入 | 0 | shown=1158 dropped=0 | 0 |
| 未登入（暫時 HOME） | 0 | shown=1157 dropped=0 | 0 |

## 第 2、3 項：片中廣告

指令：`yt-play ykSHce1y3xQ 230`，不設 `OMNIPLAY_YT_ADS`。已登入 5 次，加 1 次在視窗開啟 90 s 時縮小視窗（`NFVIEW_UI_SCRIPT=90:minimize`）。未登入 1 次。

| 執行 | 片頭廣告 | 113566（index 1） | 204500（index 2） | 正片畫面 | 結果 | 結束碼 |
|---|---|---|---|---|---|---|
| login-1 | 播完，shown=144 | `play_on` | `stop` | 4735，198.01 s | 片中廣告訊息 | 1 |
| login-2 | 播完，shown=144 | `play_on` | `stop` | 4720，198.06 s | 片中廣告訊息 | 1 |
| login-3 | 播完，shown=144 | `play_on` | `stop` | 4738，197.90 s | 片中廣告訊息 | 1 |
| login-4 | 播完，shown=144 | `play_on` | `stop` | 4738，197.94 s | 片中廣告訊息 | 1 |
| login-5 | 播完，shown=144 | `play_on` | `stop` | 4738，197.94 s | 片中廣告訊息 | 1 |
| login-min | 播完，shown=144 | `play_on` | `stop` | 4738，197.92 s | 片中廣告訊息 | 1 |
| anon-1 | 播完，shown=144 | `play_on` | `play_on` | 5503，229.80 s | 播到 230 s | 0 |

- 7 次都沒有 `midroll index=` 與 `the video goes on at` 的 log。片中廣告的播放路徑沒有執行到。
- 聲音停止的誤差、接著播的位置與視窗縮小時的廣告播放，這次都量不到。
- 縮小視窗那次的 log 有 `minimize`。之後照常播到約 198 s，和其他 5 次相同。

### 204500 的 `stop` 原因

6 次的 log 都相同：

- `ads stop: not known:` 後面有 3 個 `item without a video`。3 個都是 `aboutThisAdRenderer+aboveFeedAdLayoutRenderer+adSlotRenderer`，`slotType=SLOT_TYPE_ABOVE_FEED`。2 個的 `triggerEvent=SLOT_TRIGGER_EVENT_LAYOUT_ID_ENTERED`，1 個的值在寫 log 時過濾成 `<long>`。
- 同一個回應還有 4 個 `not listed: the item has no video id`（ad3～ad6）。這 4 個是 `inPlayerAdLayoutRenderer` 的項目，`slotType=SLOT_TYPE_IN_PLAYER`。
- 回應裡沒有能播的影片廣告。如果有，log 會有 `midroll index=2 pos=204500 ads=`。
- 播放在約 198 s 停止，沒有播過 204500。畫面顯示「這部影片有片中廣告，播放器還不支援」。

### 和網頁的比較

- Y-ADS-OBS12 的網頁在 204500 收到的回應有 `playerAds`，沒有 `adSlots`，正片照常播。
- `SLOT_TYPE_ABOVE_FEED` 看起來是頁面上方的版位，不是播放器裡的影片。網頁遇到這種項目會不會停，這次沒有觀察。
- 要 lead 判斷：這種項目要不要照 REQ-YT-028 的「不認得就停止」處理。

## 記錄規則

- log 寫檔前已過濾。只記欄位名稱、鍵名、itag、長度、數量、位置、verdict、影片 id。
- 沒有記 cookie、token、`visitorData` 與 URL 參數值。沒有截圖。

## 重驗：第 2 項（main 0f9d2da0，#963 Y-ADS-ABOVE-FEED 合併後）

- 日期：2026-12-26。指令同上，已登入 5 次。
- 決定 222 檢查 PASS：已登入 shown=1154 dropped=3（0.26%），未登入 shown=1124 dropped=17（1.49%），結束碼都是 0，part 46 為 0。
- 播放前的觀看位置：搜尋卡片沒有帶位置。已知最後的位置是 Y-ADS-OBS13（15:16）網頁播到的約 215 s。
- 結論：FAIL。5 次都和合併前相同，204500 是 `stop`。

| 執行 | 113566 | 204500 | `not known` 的項目 | 正片畫面 | 結束碼 |
|---|---|---|---|---|---|
| login-1 | `play_on` | `stop` | 2 個 `aboutThisAdRenderer+aboveFeedAdLayoutRenderer+adSlotRenderer`，1 個另有 `adsEngagementPanelContentRenderer+contentRenderer` | 4738，197.93 s | 1 |
| login-2 | `play_on` | `stop` | 3 個 `aboutThisAdRenderer+aboveFeedAdLayoutRenderer+adSlotRenderer` | 4739，197.95 s | 1 |
| login-3 | `play_on` | `stop` | 3 個，都另有 `adsEngagementPanelContentRenderer+contentRenderer` | 4738，197.91 s | 1 |
| login-4 | `play_on` | `stop` | 3 個 `aboutThisAdRenderer+aboveFeedAdLayoutRenderer+adSlotRenderer` | 4738，197.91 s | 1 |
| login-5 | `play_on` | `stop` | 3 個 `aboutThisAdRenderer+aboveFeedAdLayoutRenderer+adSlotRenderer` | 4738，197.91 s | 1 |

- 15 個項目都是 `slotType=SLOT_TYPE_ABOVE_FEED`，都記成 `item without a video`。
- 只有 3 個 renderer 名稱的項目也判定不認得。log 沒有寫是哪個條件不符，所以不能確認原因（例如項目裡有沒有影片 id）。
- 5 次都沒有 `midroll index=` 的 log。片中廣告的路徑還是沒有執行到。
- lead 決定 244：先開 log 任務記錄不符的條件。

## 決定 244 的 log：第 2 項（main 6c5bc247，#967 Y-ADS-ABOVE-FEED-LOG 合併後）

- 日期：2026-12-26。#967 只加 log 與測試，判斷規則不變。
- 決定 222 播放檢查：已登入 shown=1162，未登入 shown=1161，dropped 都是 0，結束碼都是 0。
- 播放前的觀看位置：搜尋卡片沒有帶位置。已知最後的位置是上一節重驗時 omniplay 播到的約 198 s。
- 結論：4 次都在 204500 收到 `stop`，和合併前相同。`not above the feed:` 後面的路徑 4 次都相同。

| 執行 | 113566 | 204500 | `item without a video` | 正片畫面 | 結束碼 |
|---|---|---|---|---|---|
| login-1 | `play_on` | `stop` | 1 個 | 4738，197.92 s | 1 |
| login-2 | `play_on` | `stop` | 1 個 | 4738，197.92 s | 1 |
| login-3 | `play_on` | `stop` | 1 個 | 4738，197.91 s | 1 |
| login-4 | `play_on` | `stop` | 1 個 | 4739，197.96 s | 1 |

- login-1、login-2 的路徑沒有記完整。原因：記錄時的過濾規則遮掉了 2 種文字。一是 40 字元以上鍵名，二是 `?` 後面的文字。
- login-3、login-4 改了過濾規則：只有每一段都是鍵名或 `?` 的路徑，才完整寫出。
- 項目是 `aboutThisAdRenderer+aboveFeedAdLayoutRenderer+adSlotRenderer`，`slotType=SLOT_TYPE_ABOVE_FEED`。
- `not above the feed:` 後面的路徑：

```text
video key aboveFeedAdLayoutRenderer.renderingContent.topBannerImageTextIconButtonedLayoutViewModel.?
```

- 只有 1 條路徑，沒有 `(+N more)`。
- 最後一段是 `?`。依 `known_key`，這個鍵名以 `videoId` 結尾（不分大小寫），但不在已知名稱的清單中。這個鍵直接在橫幅的 `topBannerImageTextIconButtonedLayoutViewModel` 下面，不在 `onTap`、`innertubeCommand`、`watchEndpoint` 這類連結的路徑中。
- 4 次都沒有 `midroll index=` 的 log。

## 重驗：第 2 項（main 97a7add4，#973 Y-ADS-ABOVE-FEED-2 合併後）

- 日期：2026-12-26。
- 決定 222 播放檢查：已登入 shown=1157，dropped 5（0.43%）。未登入 shown=1151，dropped 8（0.69%）。結束碼都是 0。
- 播放前的觀看位置：搜尋卡片沒有帶位置。yt-play 不讀帳號的位置，每次從 0 s 開始。
- 結論：PASS。第 4 次載入有實際的片中廣告，廣告播完後正片從片中位置接著播。

| 執行 | 113566 | 204500 | 片中廣告 | 結束碼 |
|---|---|---|---|---|
| login-1 | `play_on` | `play_on` | 沒有 | 0 |
| login-2 | `play_on` | `play_on` | 沒有 | 0 |
| login-3 | `play_on` | `play_on` | 沒有 | 0 |
| login-4 | `play_on` | `ads n=1` | 1 則，itag 137+140 | 0 |

- 4 次都沒有 `not known`。ABOVE_FEED 的橫幅不再讓 204500 停止。
- login-4 的經過：

| 時間（`[ui] t=`） | log | 說明 |
|---|---|---|
| 211.714 | `stage over pos=204.501` | 正片在 204.501 s 停止，比片中位置晚 1 ms |
| 211.986 | 廣告的 `first frame` | 正片停止後 272 ms 出現廣告的畫面 |
| 227.572 | `ad stage over via=ended` | 廣告播完，shown=360，15.50 s |
| 227.818 | 正片的 `first frame`，`seek first frame pts=204.500s` | 廣告結束後 246 ms，正片從 204.500 s 接著播 |

- 接著播之後，正片播到 230 s 的上限。畫面是 shown=593，24.70 s，dropped 0。結束碼 0。
- 正片前段：shown=4909，205.04 s，dropped 0。
- 視窗縮小時的播放，這次沒有測。
