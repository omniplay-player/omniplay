# qa 觀察紀錄：R-UXDATA（UX-FLOW 的網頁版觀察）

- issue：#138。需求：`docs/requirements/ux-flow.md`（sa 66b91cf）。lead 決定 73、74。
- 日期：2026-12-15 03:42～04:01。
- 瀏覽器：lead 開的 Chrome，CDP `127.0.0.1:9336`。使用者已登入。視窗 913×901。
- 播放租約：R-UXDATA，03:52:49 發放，04:00:28 歸還。

## 記錄方法

- 網路：CDP 的 Network 事件。記錄程式在寫檔前過濾，只記主機、路徑、METHOD、狀態碼、GraphQL 的 operation 名稱與變數名稱、Falcor 路徑、回應的欄位名稱。
- 畫面：`Runtime.evaluate` 只讀取元件是否存在、位置、大小與 `video` 的時間。
- 操作：CDP 的滑鼠輸入（移動、點選、捲動）與 `Page.navigate`。沒有注入腳本，沒有改頁面。
- 沒有截圖。沒有記錄 cookie、token、帳密、email、`authURL`、URL 參數值、原始內容、設定檔名稱。

## A. 不需要播放

### A1 展開卡片的延遲

方法：滑鼠移到首頁 1 張海報中央，之後不動。每 10 ms 檢查 1 次卡片元素（`modal-motion-container-MINI_MODAL`）。每次之前先把滑鼠移開 2.5 秒。

| 次 | 卡片元素出現（ms） | 完全展開（ms） |
|---|---|---|
| 1 | 420 | 585 |
| 2 | 426 | 736 |
| 3 | 420 | 777 |
| 4 | 429 | 571 |
| 5 | 425 | 571 |

- 「完全展開」的條件：寬度至少是海報的 1.3 倍，而且不透明度是 1。展開後約 400×390 px（海報 270×152 px）。
- 2 個量測分開做，各 5 次。數值含每次檢查的延遲（約 10～20 ms）。
- 滑鼠移開後 300 ms，卡片元素已經不在。

卡片的內容：

```
+--------------------------------------+
|  預告影片                  [聲音開關] |
+--------------------------------------+
| [播放] [+清單] [評分]        [展開 v] |
| 種類  分級  集數或季數  畫質          |
| 標籤 • 標籤 • 標籤                    |
+--------------------------------------+
```

- 按鈕：播放、加入我的清單、評分、展開成詳細頁，與預告的聲音開關。
  - 播放按鈕的文字依狀態不同：「播放」、「接續播放」、「下一集」。
  - 評分按鈕展開後有 3 個選項：不喜歡、喜歡、非常喜歡。
- 資訊（沒有看過的片）：種類（例如「節目」）、分級（例如 `16+`）、集數（例如「共 20 集」）或「迷你影集」、畫質（「高畫質」）、3 個類型或氣氛標籤。
- 資訊（看到一半的片）：目前的季與集、已看的分鐘數和總分鐘數。
- 這次沒有取樣到電影的卡片，所以電影的「長度」沒有觀察。

### A2 詳細頁

開了 1 部電影（`20557937`）與 1 部影集（`82175564`）的詳細頁。2 個都是 `/title/<id>`。

| 資料 | 請求（`POST www.netflix.com/graphql`） | 欄位 |
|---|---|---|
| 演員 | `DetailModal` | `data.unifiedEntities[].cast.edges[].node`：`personId`、`name`（`Person`） |
| 導演、主創、編劇 | `DetailModal` | `directors`、`creators`、`writers`，結構和 `cast` 相同 |
| 類型 | `DetailModal` | `genreTags.edges[].node`：`genreId`、`name`（`Genre`） |
| 氣氛標籤 | `DetailModal` | `moodTags[]`：`id`、`displayName`、`isMood`、`isDisplayable` |
| 類似內容（id） | `DetailModal` | `similars[]`：`videoId`（`Movie` 或 `Show`） |
| 類似內容（細節） | `VideoDetailsModalSimilars` | `data.entities[]`，變數有 `ids` |
| 季 | `PreviewModalEpisodeSelector` | `data.videos[].seasons.edges[].node`（`Season`），變數 `showId`、`seasonCount` |
| 集 | `PreviewModalEpisodeSelectorSeasonEpisodes` | `data.videos[].episodes.edges[].node`（`Episode`），變數 `seasonId`、`count` |
| 預告 | `DetailModalTrailers` | 變數 `videoIds` |

- `DetailModal` 的變數名稱有 `unifiedEntityId`、`artworkContext`、`promoVideoId`、`textEvidenceUiContext` 等 16 個。
- `DetailModal` 也帶分級 `contentAdvisory.maturityLevel`、`maturityDescription` 與 `runtimeSec`、`seasons.totalCount`。

### A3 我的清單

在影集 `82175564` 的詳細頁操作。操作前，這部片不在清單（按鈕圖示是 `PlusMedium`）。

| 動作 | 請求 | METHOD | 變數名稱 | 狀態碼 | 回應的欄位 |
|---|---|---|---|---|---|
| 加入 | `/graphql` `AddToPlaylist` | POST | `entityId`、`trackId` | 200 | `data.addEntityToPlaylist.entity`：`isInPlaylist`、`isInRemindMeList`、`videoId`、`unifiedEntityId`、`title` |
| 移除 | `/graphql` `RemoveFromPlaylist` | POST | `entityId`、`trackId` | 200 | `data.removeEntityFromPlaylist.entity`，欄位同上 |

- 加入後，詳細頁的按鈕換成另一個元件（`data-uia` 不再是 `add-to-my-list`）。移除後換回 `add-to-my-list`，圖示是 `PlusMedium`。
- 移除後，網頁版重新送 1 次 `DetailModal`。
- 首頁的清單排：重新載入首頁後，清單排有 7 張海報，沒有這部片。操作前沒有記下清單排的內容，所以只能確認這部片不在清單排。
- 首頁讀取清單排：清單排由 `FetchMoreSections` 載入。區塊的 `eventListeners` 有 `PinotAddToPlaylistEventListener` 與 `PinotRemoveFromPlaylistEventListener`。
- 片子本身的清單狀態在 `isInPlaylist` 欄位（首頁的 `Movie` 型別也有 `isInRemindMeList`）。

### A4 主打區與排名排

- 首頁的前 8 個區塊（主打區加 7 排）在 `GET www.netflix.com/browse` 的 HTML 裡，是內嵌的 GraphQL 快取。沒有另外的請求。
  - 根欄位：`pinotBrowsePage(...)`、`currentProfile`、`account`、`genres(...)`、`notifications(...)`。
  - 主打區：`PinotSingleItemSection` 的 `entity` 是 `PinotStandardBillboardEntityTreatment`。欄位有 `promotedEntity`、`buttons`、`callouts`、`contextualArtwork`、`contextualSynopsis`、`promoVideo`、`availabilityEvidence(...)`、`loggingData`。
  - 其他排：`PinotCarouselSection`，欄位有 `displayString`（排名稱）、`entities`、`sectionTreatment`、`eventListeners`、`loggingData`。
- 往下捲時，其他排由 `POST /graphql` `FetchMoreSections` 載入。這次捲到底送了 6 次，共 48 排。
  - 變數名稱有 `pageId`、`sectionsAfterCursor`、`sectionCount`、`pageSize`、`carouselPageSize`，還有許多 `imageParamsFor*`，其中有 `imageParamsForRankedBoxart`。
  - 回應：`data.page.sections.edges[].node.entities.edges[].node`。
- 排名排：排裡的片用 `PinotRankedBoxshotEntityTreatment`，一般排用 `PinotStandardBoxshotEntityTreatment`。2 種的欄位名稱相同：`contextualArtwork`、`displayString`、`id`、`loggingData`、`onPress`、`unifiedEntity`。
  - 沒有看到名次欄位。推定名次就是排裡的順序。畫面上有 14 張排名海報（`ranked-card`）。

## B. 需要播放

播放：影集 `82175564` 第 1 季第 1 集（`82702220`，長度 3899 秒）。網頁版從書籤位置 1024 秒開始。

### B1 片頭

開始播放後 0.9～2.7 秒的請求：

| 時間（秒） | 請求 | 內容 |
|---|---|---|
| 0.9 | `/graphql` `PlaybackStartData` | `playableVideos[].logicalEndOffsetSec` |
| 0.9 | `/nq/website/memberapi/release/pathEvaluator` | Falcor `["videos",82702220,"current","preplay",<id>,"experience"]` |
| 1.1 | `/msl/playapi/cadmium/licensedmanifest/1` | MSL，內容加密，沒有讀 |
| 1.7 | `/graphql` `PlayerMetadataData` | `entities[]`：`startRecapOffsetMs`、`endRecapOffsetMs`、`startCreditOffsetMs`、`endCreditOffsetMs`、`logicalEndOffsetSec` |
| 1.7 | `/graphql` `PlayerMetadataTrackIds` | `nextEpisodeTrackId` |
| 2.2 | `/graphql` `CLCSInterstitialPlaybackAndPostPlayback` | `clcsInterstitialPostPlayback` |
| 2.3 | `pathEvaluator` | Falcor `["videos",82702220,"advisories"]` |
| 2.7 | `pathEvaluator` | Falcor `["videos",82702220,"postplay"]` |

- 片頭位置的來源：可讀的回應裡沒有片頭（intro）的欄位。`PlayerMetadataData` 只有前情提要（recap）與片尾名單（credit）的位置。推定片頭位置在 `licensedmanifest` 裡。這個請求用 MSL 加密，所以沒有確認。
- 第 1 集：用進度條跳到 0 秒，播到 152.9 秒，沒有出現「跳過」按鈕。第 1 集的片頭可能在 153 秒以後，或沒有片頭。
- 第 2 集（見 B2 的自動播放）：開始後 5.9 秒有「略過介紹」按鈕（`player-skip-intro`）。位置在畫面右下（799,773，66×24 px）。第 2 集只播了約 5 秒，所以按鈕消失的時間沒有觀察。

### B2 下一集與倒數

用進度條跳到 3659 秒（結尾前 240 秒），等按鈕出現。

| 時間 | 本集位置（秒） | 畫面 |
|---|---|---|
| 04:00:03.5 | 3825.3 | 右下出現 2 個按鈕：「查看工作人員名單」（`watch-credits-seamless-button`）與「下一集」（`next-episode-seamless-button-draining`） |
| 04:00:08.5 | 3830.3 | 「下一集」按鈕的倒數動畫結束（`-draining` 字尾不見） |
| 04:00:08.8 | 第 2 集 5.9 | 自動開始播放第 2 集（`82702221`，長度 4080 秒） |

- 倒數：從按鈕出現到第 2 集開始約 5.3 秒。按鈕上沒有數字，倒數用按鈕的填滿動畫表示。
- 倒數秒數的來源：Falcor `["videos",<id>,"postplay"]` 的 `currentEpisodeSeamlessData.seamlessCountdownSeconds`。同一處也有 `seamlessStart`、`seamlessStartMillis`、`seamlessEnd`、`seamlessEndMillis`、`autoplay`、`autoplaySeconds`。數值沒有記錄。
- 片尾位置：按鈕在 3825 秒出現。`PlaybackStartData` 與 `PlayerMetadataData` 都有 `logicalEndOffsetSec`。推定按鈕在這個位置出現，數值沒有記錄。
- 按鈕位置：畫面右下，在控制列上方。「查看工作人員名單」在 (659, 835)。「下一集」在 (783, 835)。

**和指示不同的地方：** 指示要在倒數結束前關閉播放頁。qa 在按鈕出現後讀取倒數動畫的設定，花了約 10 秒，倒數先結束了。第 2 集自動播放約 5 秒（04:00:08.8～04:00:13.5），之後 qa 跳到首頁。第 2 集的書籤可能更新到 5～10 秒。

### B3 片尾推薦

- 這次是影集，沒有播完電影，所以電影的推薦沒有觀察。
- 影集的片尾資料在 Falcor `["videos",<id>,"postplay"]`。欄位名稱：
  - 頂層：`type`、`autoplay`、`autoplaySeconds`、`items`、`itemCount`、`itemsInitialIndex`、`actions`、`actionsInitialIndex`、`currentEpisodeSeamlessData`、`seasonRenewal`、`requestId`。
  - `items[]`：`type`、`videoId`、`unifiedEntityId`、`title`、`synopsis`、`runtime`、`year`、`maturityRating`、`seasons`、`seasonsLabel`、`ancestorId`、`ancestorTitle`、`rating.userThumbsRating`、`assets.BACKGROUND`、`assets.DISPLAY_ART`。
  - `items[].actions[]`：`type`、`name`、`videoId`、`trackId`、`episode`、`season`、`autoPlay`、`autoPlaySeconds`、`bookmarkPosition`、`ignoreBookmark`、`seamlessStart`、`seamlessEnd`。
- `items[]` 的結構可以放推薦片。電影的片尾是否用同一個路徑，沒有觀察。

### B4 結束

- 04:00:13 跳到首頁。首頁沒有 `video` 元素。
- 04:00:28 執行 `tools/nflease.py return`，`holder: none`。
- 網頁版沒有 license 釋放的 log 可以確認。

## C. 不觀察

### 連續播放的確認（REQ-UX-033）

官方說明中心〈Why Netflix asks, 'Are you still watching?'〉（https://help.netflix.com/en/node/114059 ，2026-12-15 讀取）：

- 電視與電視串流裝置：連續觀看 3 集，而且連續 90 分鐘，出現詢問。
- 其他裝置：連續觀看同一部影集 3 集，期間沒有用播放器控制項，出現詢問。

網頁版屬於「其他裝置」。這和需求的暫定條件（連續 3 集、沒有操作）相同。

## 觀察（交 lead 與 sa）

1. 首頁主打區與詳細頁的預告會自動播放。這時有 `licensedmanifest`，詳細頁還有 `/nq/msl_v1/cadmium/pbo_licenses/...`。只看首頁與詳細頁時，網頁版也會取得預告的 license。
2. 展開卡片的延遲約 420 ms（元素出現）到 570～780 ms（完全展開）。需求暫定 0.5 秒。
3. 下一集的倒數約 5 秒，不是暫定的 10 秒。秒數來自 `seamlessCountdownSeconds`，可能依片子不同。
4. 第 1 集在 0～153 秒沒有「跳過」按鈕，第 2 集在 5.9 秒有。片頭位置要從 manifest 取得時，要確認 omniplay 的 manifest 有沒有這個資料。
5. 首頁有 1 排的名稱含設定檔名稱。這份紀錄沒有寫出排名稱。
