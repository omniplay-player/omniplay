# qa 報告：TD-NF-HOME-PINOT 驗收 6（Netflix 帳號實測）

- **Issue：** #350（PR #351）
- **合併 commit：** `4c267925`。執行檔：用 `git archive` 取出後 build，31228040 bytes，和 platform 的報告相同。sha256 開頭 `dc901b0e5bb3c6ce`。
- **日期：** 2026-12-18 17:44～17:48
- **租約：** `NF-ACCT-1218`（lead 發）。`omniplay` 的指令都在同 1 次 `tools/nflease.py run` 內執行。沒有播放。
- **網頁版：** lead 開的測試瀏覽器（CDP `127.0.0.1:9336`，無頭）。設定檔選擇畫面點 #2 1 次（lead 同意，和 omniplay 用的設定檔相同）。之後只用 `window.scrollBy` 往下捲動。
- **記錄：** 只記排名稱、片子 id、欄位名稱、數字。排名稱中的設定檔名稱寫成 `<設定檔>`。沒有截圖。

## 結果：FAIL

`catalog home` 與 `browse` 都沒有用到 Pinot。2 個指令的 log 都有 1 行：

```
[catalog] pinot failed: no cache; using loco
```

所以首頁的排仍然是 `loco` 的排。和網頁版比對的條件也不符合（見下表）。

## 步驟與數值

| 步驟 | 時間 | 結果 |
|---|---|---|
| 1. W1：網頁版讀前 10 排 | 17:44:43 | 見下表 |
| 2. O1：`omniplay catalog home 10 1` | 17:44:44 | 結束碼 0。`pinot failed: no cache; using loco`。10 排，有 `context` |
| 3. W2：網頁版重新開首頁，讀前 10 排 | 17:46:01（W1 後 78 秒） | 見下表 |
| 5. `browse`：首頁與「我的清單」頁，不播放 | 17:48:00 | 結束碼 0。`pinot failed: no cache; using loco` 1 行。`page=my ready ms=520 service=netflix rows=1`，Netflix 這排有 6 張海報（`posters loading visible=6`） |

| 排 | W1 | W2 | O1 | O1 的 `context` |
|---|---|---|---|---|
| 1 | 室友同樂夜首選 | 室友同樂夜首選 | 接下來就看這部 | `popularTitles` |
| 2 | `<設定檔>`，請繼續觀賞 | `<設定檔>`，請繼續觀賞 | `<設定檔>`，請繼續觀賞 | `continueWatching` |
| 3 | 因為您觀賞過《身為暗殺者的我明顯比勇者還強》 | 同 W1 | 韓國另類幽默喜劇節目 | `genre` |
| 4 | 韓國驚悚與懸疑推理節目 | 同 W1 | 亞洲友情相關電視戲劇 | `genre` |
| 5 | 重新回味 | 同 W1 | 因為您觀賞過《遭到流放的轉生重騎士憑藉遊戲知識大開無雙》 | `similars` |
| 6 | 因為您觀賞過《兒子的戰爭》 | 同 W1 | 因為您觀賞過《薛西弗斯的神話》 | `similars` |
| 7 | 由女性挑大梁的亞洲節目 | 同 W1 | 重新回味 | `watchAgain` |
| 8 | 因為您觀賞過《德魯納酒店》 | 獲獎肯定的韓國節目 | 因為您觀賞過《重生：最後的英雄》 | `similars` |
| 9 | Netflix 最新作品 | 同 W1 | 值得狂嗑的韓國節目 | `genre` |
| 10 | 亞洲浪漫時代經典 | 因為您觀賞過《嫉妒的化身》 | Netflix 最新作品 | `newThisWeek` |

## 判定

| 項目 | 判定 | 證據 |
|---|---|---|
| 4. W1 與 O1 相同的排名稱數 ≥ W1 與 W2 相同的數 | FAIL | W1 與 O1：3 個（`<設定檔>`，請繼續觀賞、重新回味、Netflix 最新作品）。W1 與 W2：8 個。O1 觀察的參考值是 3，和這次相同 |
| `pinot failed` | 出現 | 種類 `no cache`。`catalog home` 1 次，`browse` 1 次 |
| 「我的清單」頁有沒有片子 | 有 | Netflix 排 `rows=1`，6 張海報。網頁版的對應排是「我的口袋名單」（捲動後第 31 排） |
| `context` | 有 | O1 的 10 排都有 `context`。前 10 排沒有排名排與我的清單排。同時用 v0.5.0-rc.2 執行 `catalog home 22 40`：22 排中也沒有 `queue`（我的清單）排 |
| license | 沒有新的 | 沒有播放。`browse` 的 log 沒有 `license` 行 |

## `no cache` 的位置（qa 讀程式碼）

- `src/catalog.rs` 的 `pinot_page`：`msl::react_context(&html)` 傳回 `None` 時是 `NoCache`。
- `src/catalog_pinot.rs` 的 `from_context`：`/models/graphql/data` 不存在或不是物件時也是 `NoCache`。
- 網頁版同一時間的 `netflix.reactContext.models` 有 `graphql` 鍵（見 O6）。omniplay 讀到的 `/browse` 是哪一種情況，log 看不出來。
- 依 lead 的指示，`pinot failed` 的種類通知 pm，另登錄小任務。

## O6（NF-OBS-NEXT 第 27 項），W1 與 W2 同時擷取

- 方法：CDP `Network.enable` 加 `Network.requestWillBeSent`，只讀 `postData` 的 `operationName` 與 `variables`。`FetchMoreSections` 的回應只記欄位名稱與 `__typename`。沒有讀 header，沒有記 URL 的參數值。
- 首頁開啟到捲動結束（8 次 `scrollBy`）送出的 GraphQL：`CLCSInterstitialLolomo` 1 次、`DetailModal` 1 次、`MiniModalQuery` 48 次、`FetchMoreSections` 6 次。6 次都是 HTTP 200。

### (1) `FetchMoreSections` 的 `variables`

| 欄位 | 值 |
|---|---|
| `pageId` | 格式 `PS_<uuid>_L2_N<數字>`（W1 是 `N1`，W2 是 `N5`） |
| `sectionsAfterCursor` | base64 的 JSON，長度 156～160，鍵是 `pageId`、`sectionId`、`idx` |
| `sectionCount` | 8 |
| `pageSize` | 40 |
| `carouselPageSize` | 13 |
| `fetchHighResCards` | true |
| `loceEnabled` | true |
| `includeSearchDestinationCards`、`channelsCardV2Enabled`、`enableTheming`、`eddEnabled`、`includeEntryPointSectionBackground` | false |

- `imageParamsFor*` 有 29 個：`AppIcon`、`BillboardLogo`、`BrandLogo`、`Channel`、`ChannelLogo`、`CharacterCircle`、`CloudGameBoxart`、`CloudGameBoxartHighRes`、`ContinueWatchingBoxart`、`ContinueWatchingBoxartHighRes`、`CreatorHubHeaderAvatar`、`EntryPointBackground`、`EntryPointLogo`、`EntryPointSectionBackground`、`HorizontalBillboardBackground`、`HubHeaderBackground`、`HubHeaderMobileBackground`、`MobileGameBoxart`、`MobileGameBoxartHighRes`、`PodcastEpisodicLogo`、`PodcastEpisodicStill`、`PodcastEpisodicStillHighRes`、`RankedBoxart`、`SportClipStill`、`SportClipStillHighRes`、`StandardBoxart`、`StandardBoxartHighRes`、`VerticalBackgroundFallback`、`VerticalBillboardBackground`。
- 例：
  - `imageParamsForStandardBoxart`：`{"artworkType":"SDP","dimension":{"width":342,"height":192},"features":{"enableLockBadgeChecks":true,"fallbackStrategy":"STILL"}}`
  - `imageParamsForStandardBoxartHighRes`：同上，`width` 665、`height` 375。
- 全文在 qa scratchpad 的 `nfa/w1.json`。

### (2) 回應中 1 個區塊的結構

```
data.page                       __typename PinotDefaultBrowsePage; id
  .sections                     __typename PinotSectionConnection; totalCount
    .edges[]                    __typename PinotSectionEdge（1 次回應 8 個）
      .node                     __typename PinotCarouselSection
        _id, id, displayString, version, eventListeners[]
        .entities               __typename PinotEntityConnection; edges, pageInfo, totalCount
        .loggingData            __typename PinotSectionLoggingData; sectionLoggingId, trackId（數字）
        .sectionTreatment       __typename PinotStandardSectionTreatment; showTrailingBetaBadge
    .pageInfo                   __typename PageInfo; endCursor, hasNextPage
```

- W1 的 6 次回應共 41 個區塊，都是 `PinotCarouselSection`。

### (3)、(4)

- (3) 內嵌快取：17:44 時 qa 在 `netflix.reactContext` 中找名稱剛好是 `sections` 的鍵，沒有找到。18:20 的結果見下方 DEF-NF-PINOT-NOCACHE 一節：快取在 `models.graphql.data`，`ROOT_QUERY` 有 `pinotBrowsePage`。
- (4) 「我的清單」排用哪個欄位：沒有記到每個區塊的欄位值。
- 使用者在 17:41 開始播放，lead 指示等待期間不送新的 Netflix 請求。(4) 待下次租約。

## DEF-NF-PINOT-NOCACHE：網頁版 `models.graphql` 的形狀（2026-12-18 18:20）

- **交接：** lead `pinot-nocache-qa.md` 與它的回覆（使用者播完後開 `/browse` 1 次）。
- **方式：** 使用者的播放在 18:18:58 停止。18:20:19 在 9336 開 `/browse` 1 次，每 0.5 秒檢查 `netflix.reactContext`。只用 `Runtime.evaluate` 讀鍵名、型別與數量，讀完回到 `about:blank`（約 20 秒）。沒有播放。
- **設定檔選擇畫面：** 又出現 1 次。8 秒內選擇畫面沒有消失，照 lead 的決定點 #2 1 次。點了以後 500 ms 內 `reactContext` 出現，選擇畫面消失。

| 項目 | 結果 |
|---|---|
| 1. `Object.keys(netflix.reactContext.models.graphql)` | `data`（只有這 1 個鍵） |
| 2. `typeof ...graphql.data` | `object` |
| 3. `data` 的鍵 | 371 個。前 15 個的名稱（刪掉 `:` 之後的參數）：`Genre` 2 個、`ROOT_QUERY`、`ProfileIcon` 與 `Profile` 各 5 個、`Notification` 2 個。有 `ROOT_QUERY` |
| 4. `ROOT_QUERY` 的鍵（刪掉參數） | `__typename`、`genres`、`account`、`currentProfile`、`notifications`、`pinotBrowsePage`。有 `pinotBrowsePage` |
| 5. 其他位置 | 不需要：鍵在 `models.graphql.data` |
| `window` 上名稱含 `apollo`、`graphql`、`cache` 的全域變數 | `caches`、`Cache`、`CacheStorage`（瀏覽器內建）。沒有 `apollo` 或 `graphql` 的全域變數 |

- `data` 的鍵中，參數部分有設定檔與通知的識別碼。qa 沒有記這些值，scratchpad 的檔案也已刪掉參數。
- 網頁版選好設定檔後的 `/browse` 有 `src/catalog_pinot.rs` 要的路徑（`/models/graphql/data` → `ROOT_QUERY` → `pinotBrowsePage`）。
- 網頁版這次先顯示設定檔選擇畫面。選擇畫面的 `models.graphql` 形狀 qa 沒有讀（點 #2 之前沒有讀）。omniplay 讀到的 `/browse` 是不是選擇畫面，log 看不出來 **[不確定]**。

## 原始資料

- qa scratchpad 的 `nfa/run2.sh`、`nfa/web_pinot.mjs`、`nfa/w1.json`、`nfa/w2.json`、`nfa/o1.txt`、`nfa/bpn.log`（本機，沒有 commit）。

## 驗收 6 重做：DEF-NF-PINOT-GATE 第 2 步合併後（2026-12-18 20:52～20:55）

- **合併 commit：** `191cc56e`。執行檔：用 `git archive` 取出後 build，31291440 bytes，和 platform 的報告相同。sha256 開頭 `8cef54611421fc7b`。
- **租約：** `TD-NF-HOME-PINOT`（lead 發，到 21:10）。`omniplay` 的指令都在同 1 次 `tools/nflease.py run` 內執行。omniplay 沒有播放。20:55 歸還。
- **網頁版：** 9336。W1 出現設定檔選擇畫面，點 #2 1 次。W2 沒有出現。捲動只用 `window.scrollBy`。結束時回到 `about:blank`。
- **同時播放：** 使用者在 `w1A:pBV` 播 Disney+（HLS）。

### 結果：FAIL

- 快取讀到了，但 Pinot 之後失敗，種類是新的 `graphql error`。首頁仍是 `loco` 的排。
- `catalog home` 與 `browse` 的 log 相同：

```
[catalog] pinot cache: read from models.graphql assignment
[catalog] pinot failed: graphql error; using loco
```

| log | `catalog home` | `browse` |
|---|---|---|
| `read from models.graphql assignment` | 1 行 | 1 行 |
| `pinot failed` | 1 行（`graphql error`） | 1 行（`graphql error`） |
| `pinot start page:` | 0 行 | 0 行 |
| `cache outside reactContext` | 0 行 | 0 行 |
| `license`、`E123`、`Quota`、`LEASE`、`panic` | 0 行 | 0 行 |

- `graphql error` 的位置（qa 讀程式碼）：`src/catalog_pinot.rs` 的 `parse_fetch_more`。`FetchMoreSections` 的回應有非空的 `errors` 時是這個種類。
  - 所以快取讀取成功之後，omniplay 送了 `FetchMoreSections`，回應有 GraphQL 的錯誤。
  - 錯誤的內容 log 沒有印，qa 也沒有讀 **[不確定]**。
- 網頁版同一時間送的 `FetchMoreSections` 6 次都成功（W1、W2 各 6 次）。

| 排 | W1 | W2 | O1 | O1 的 `context` |
|---|---|---|---|---|
| 1 | 想進入冬眠模式了嗎？ | 重新回味 | 接下來就看這部 | `popularTitles` |
| 2 | `<設定檔>`，請繼續觀賞 | `<設定檔>`，請繼續觀賞 | `<設定檔>`，請繼續觀賞 | `continueWatching` |
| 3 | （沒有名稱） | 因為您觀賞過《薛西弗斯的神話》 | 韓國另類幽默喜劇節目 | `genre` |
| 4 | 因為您觀賞過《薛西弗斯的神話》 | 因為您觀賞過《兒子的戰爭》 | 亞洲友情相關電視戲劇 | `genre` |
| 5 | 因為您觀賞過《兒子的戰爭》 | 接下來就看這部 | 因為您觀賞過《遭到流放的轉生重騎士憑藉遊戲知識大開無雙》 | `similars` |
| 6 | 接下來就看這部 | （沒有名稱） | 因為您觀賞過《薛西弗斯的神話》 | `similars` |
| 7 | 國際對抗強權電視戲劇 | 來自世界各地的超殺喜劇 | 重新回味 | `watchAgain` |
| 8 | 來自世界各地的超殺喜劇 | 因為您觀賞過《愛情的溫度》 | 因為您觀賞過《重生：最後的英雄》 | `similars` |
| 9 | 令人神魂顛倒的韓劇 | 令人神魂顛倒的節目 | 值得狂嗑的韓國節目 | `genre` |
| 10 | Netflix 最新作品 | Netflix 最新作品 | Netflix 最新作品 | `newThisWeek` |

| 項目 | 判定 | 證據 |
|---|---|---|
| W1 與 O1 相同的排名稱數 ≥ W1 與 W2 相同的數 | FAIL | W1 與 O1：4 個（`<設定檔>`，請繼續觀賞、薛西弗斯的神話、接下來就看這部、Netflix 最新作品）。W1 與 W2：6 個（沒有名稱的排不算，只有順序不同的排也算相同） |
| `read from models.graphql assignment` | 有 | 2 個指令各 1 行 |
| `pinot failed` | 有 | 2 個指令各 1 行，種類 `graphql error` |
| `browse` | 結束碼 0 | `section=netflix ready rows=20`，「我的清單」頁 `service=netflix rows=1`，`quit via=Q` |

- 原始資料：qa scratchpad 的 `ph/run.sh`、`ph/w1.json`、`ph/w2.json`、`ph/o1.txt`、`ph/o1.err`、`ph/b.log`（本機，沒有 commit）。

## DEF-NF-PINOT-FETCHMORE：網頁版 `FetchMoreSections` 的常數（2026-12-18，沒有用租約）

- **交接：** lead `pinot-step3-qa.md`（決定 122）。
- **來源：** 已有的 `Network.requestWillBeSent` 紀錄，共 5 份，每份 6 次 `FetchMoreSections`，合計 30 次：
  - 17:44 的 W1、W2（NF-ACCT-1218）
  - 19:34 的 W2（NF-PINOT-REDO）
  - 20:52 的 W1、W2（TD-NF-HOME-PINOT 重做）
- 當時的腳本只存 `postData` 的 `operationName` 與 `variables`。cursor（base64）只留長度與鍵名。沒有新送請求。
- 沒有記 `pageId` 與 cursor 的值。

| 項目 | 結果 |
|---|---|
| 1. `extensions.persistedQuery` 的 `id` 與 `version` | **沒有資料。** 當時的腳本沒有存 `extensions`。已請 pm 在 NF-OBS-NEXT 列 1 項，下次 Netflix 租約做 |
| 2. `imageParamsFor*` | 29 個。30 次的值都相同。完整值見下方 |
| 3. 第 1 次的 `sectionsAfterCursor` 是不是 null | **否。** 5 份紀錄的第 1 次都不是 null，都是 base64 的 JSON（長度 156 或 160，鍵是 `pageId`、`sectionId`、`idx`） |

- `imageParamsFor*` 與下表以外的 `variables` 只有 `pageId` 與 `sectionsAfterCursor`。30 次的其他欄位也都相同：

| 欄位 | 值 |
|---|---|
| `sectionCount` | 8 |
| `pageSize` | 40 |
| `carouselPageSize` | 13 |
| `fetchHighResCards` | true |
| `loceEnabled` | true |
| `channelsCardV2Enabled`、`eddEnabled`、`enableTheming`、`includeEntryPointSectionBackground`、`includeSearchDestinationCards` | false |

- 29 個 `imageParamsFor*` 的值（鍵依字母序，JSON 原樣）：

```
imageParamsForAppIcon: {"artworkType":"APP_ICON","dimension":{"height":200,"width":200},"formats":["WEBP","JPG","PNG"]}
imageParamsForBillboardLogo: {"artworkType":"LOGO_UNBRANDED_STACKED","dimension":{"height":260,"width":650},"formats":["WEBP","JPG","PNG"]}
imageParamsForBrandLogo: {"artworkType":"BRAND_LOGO_SMALL_FLEX","dimension":{"height":30},"features":{"graybox":false,"tone":"LIGHT"},"formats":["WEBP","JPG","PNG"]}
imageParamsForChannel: {"artworkType":"CHANNEL_TILE_BACKGROUND","dimension":{"height":192,"width":342},"formats":["WEBP","JPG","PNG"]}
imageParamsForChannelLogo: {"artworkType":"CHANNEL_LOGO_COLOR_CROPPED","dimension":{"height":44},"formats":["WEBP","PNG"]}
imageParamsForCharacterCircle: {"artworkType":"SQUAREHEADSHOT_1000x1000","dimension":{"height":200,"width":200},"formats":["WEBP","JPG","PNG"]}
imageParamsForCloudGameBoxart: {"artworkType":"SDP","dimension":{"height":192,"width":342},"features":{"fallbackStrategy":"STILL"}}
imageParamsForCloudGameBoxartHighRes: {"artworkType":"SDP","dimension":{"height":375,"width":665},"features":{"fallbackStrategy":"STILL"}}
imageParamsForContinueWatchingBoxart: {"artworkType":"SDP","dimension":{"height":192,"width":342},"features":{"fallbackStrategy":"STILL"}}
imageParamsForContinueWatchingBoxartHighRes: {"artworkType":"SDP","dimension":{"height":375,"width":665},"features":{"fallbackStrategy":"STILL"}}
imageParamsForCreatorHubHeaderAvatar: {"artworkType":"COLLECTION_AVATAR_CIRCLE","dimension":{"height":200,"width":200},"formats":["WEBP","JPG","PNG"]}
imageParamsForEntryPointBackground: {"artworkType":"MLP_ENTRY_POINT_BACKGROUND","dimension":{"width":1024},"features":{"fallbackStrategy":"STILL"}}
imageParamsForEntryPointLogo: {"artworkType":"LOGO_STACKED_CROPPED","dimension":{"height":260},"formats":["WEBP","JPG","PNG"]}
imageParamsForEntryPointSectionBackground: {"artworkType":"MLP_BACKGROUND_SHARED","dimension":{"width":3840},"formats":["WEBP","JPG","PNG"]}
imageParamsForHorizontalBillboardBackground: {"artworkType":"ECLIPSE_BILLBOARD_REDUX","dimension":{"height":544,"width":1190},"formats":["WEBP","JPG","PNG"]}
imageParamsForHubHeaderBackground: {"artworkType":"COLLECTION_HUB_HEADER","dimension":{"height":800,"width":2560},"formats":["WEBP","JPG","PNG"]}
imageParamsForHubHeaderMobileBackground: {"artworkType":"MLP_MOBILE_BILLBOARD","dimension":{"height":720,"width":1280},"formats":["WEBP","JPG","PNG"]}
imageParamsForMobileGameBoxart: {"artworkType":"APP_ICON","dimension":{"height":200,"width":200},"formats":["WEBP","JPG","PNG"]}
imageParamsForMobileGameBoxartHighRes: {"artworkType":"APP_ICON","dimension":{"height":400,"width":400},"formats":["WEBP","JPG","PNG"]}
imageParamsForPodcastEpisodicLogo: {"artworkType":"LOGO_UNBRANDED_HORIZONTAL","dimension":{"height":160,"scaleStrategy":"CONTAIN","width":600},"features":{"tone":"LIGHT"}}
imageParamsForPodcastEpisodicStill: {"artworkType":"SEGMENT_STILL","dimension":{"height":192,"scaleStrategy":"COVER","width":342},"features":{"graybox":false}}
imageParamsForPodcastEpisodicStillHighRes: {"artworkType":"SEGMENT_STILL","dimension":{"height":375,"scaleStrategy":"COVER","width":665},"features":{"graybox":false}}
imageParamsForRankedBoxart: {"artworkType":"BOXSHOT","dimension":{"height":607,"width":426},"features":{"fallbackStrategy":"STILL","suppressTop10Badge":true}}
imageParamsForSportClipStill: {"artworkType":"SPORTS_CLIP_STILL","dimension":{"height":192,"scaleStrategy":"COVER","width":342},"features":{"graybox":false}}
imageParamsForSportClipStillHighRes: {"artworkType":"SPORTS_CLIP_STILL","dimension":{"height":375,"scaleStrategy":"COVER","width":665},"features":{"graybox":false}}
imageParamsForStandardBoxart: {"artworkType":"SDP","dimension":{"height":192,"width":342},"features":{"enableLockBadgeChecks":true,"fallbackStrategy":"STILL"}}
imageParamsForStandardBoxartHighRes: {"artworkType":"SDP","dimension":{"height":375,"width":665},"features":{"enableLockBadgeChecks":true,"fallbackStrategy":"STILL"}}
imageParamsForVerticalBackgroundFallback: {"artworkType":"ECLIPSE_BOXART_BACKGROUND","dimension":{"width":500},"formats":["WEBP","JPG","PNG"]}
imageParamsForVerticalBillboardBackground: {"artworkType":"VERTICAL_BILLBOARD_PLUS","dimension":{"height":1000,"width":640},"formats":["WEBP","JPG","PNG"]}
```

## v0.6.0-rc.1 重測

- **版本：** v0.6.0-rc.1（`ac350aa67`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `cfbbd0cc7c7c384a`）
- **判定：** PASS（不用帳號的範圍，帳號實測另記）
- **日期：** 2026-12-21 10:31:31～10:31:39
- **執行環境：** 每次用新的暫時 `HOME` 與 4 個 `XDG_*`。加主 tree 的 `tools/headless.sh`，設 `OMNIPLAY_NO_AUDIO=1` 與 `NFVIEW_UI_LAYOUT=1`，每次加 `timeout 90`。指令是 `browse --fake tests/fixtures/browse`，假資料取自 `ac350aa67`。沒有送服務的請求。負載（1 分鐘平均）15.68。4 個 Pinot 任務共用同 1 次 `browse --fake`

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| 1. 排、順序、片名 id、主打區 | PASS | 引用 rc 的 `cargo test`（`docs/releases/v0.6.0-rc.1.log`）：`catalog::tests::pinot_home_rows_order_billboard`、`catalog_pinot::tests::embedded_cache_sections`、`catalog_pinot::tests::fetch_more_answer_sections` 都是 ok |
| 2. `FetchMoreSections` 與改用 `loco` | PASS | 同上：`pinot_failures_use_loco`、`pinot_fetch_more_limit`、`pinot_fetch_more_cursor_stuck` 都是 ok |
| 3. 整排分頁與 `StaleRow` | PASS | 同上：`pinot_row_paging_cursor`、`pinot_continue_watching_after_play` 都是 ok |
| 4. `browse --fake`（platform 的腳本 `2:key=enter;4:key=down;5:key=right;6:key=down;8:key=q`） | PASS | 結束碼 0。`profile service=netflix switched #1`，`page=home ready ms=502 rows=11 min_items=5`，`billboard service=netflix id=81005`，焦點 `row=1 col=0` → `row=1 col=1` → `row=2 col=0`，`quit via=Q`。log 的 `pinot` 0 行（`--fake` 不經過 `Catalog`），`panic` 0 行。`rows=11` 和 main 上 DEF-NF-PINOT-FETCHMORE 合併時相同 |
| 5. build、test | PASS | 引用 rc 的 `cargo test`（`docs/releases/v0.6.0-rc.1.log`）：lib `925 passed; 0 failed; 4 ignored`，`omniplay` 執行檔 `24 passed` |
| 6. Netflix 帳號實測（W1、O1、W2 排名稱比對） | — | 帳號實測：見本節的「Netflix 帳號確認」。main 上的結果：DEF-NF-PINOT-FETCHMORE 合併後重做 PASS（`docs/qa/DEF-NF-PINOT-FETCHMORE.md`） |
| 本檔被測試讀取 | PASS | rc 的 `catalog_pinot::tests::report_section_ends_at_next_heading` 是 ok：測試只讀「DEF-NF-PINOT-FETCHMORE」一節到下一個 `## `。本節加在檔尾不影響 `cargo test` |

### Netflix 帳號確認（2026-12-21，租約 RC-v0.6.0-NF）

- **依據：** `handoff/RC-v0.6.0-pm.md` 第 3 節。lead 發的租約，10:30 歸還。
- **方式：** `tools/nflease.py run` 開 rc.1 的 `browse` 1 次（10:29:03～10:29:46）。加主 tree 的 `tools/headless.sh`，聲音送到它的無聲裝置。設 `NFVIEW_AUDIO_STATS=1` 與 `NFVIEW_UI_LAYOUT=1`。不截圖。
- **腳本：** t=8 滑鼠移到第 0 排第 1 張，t=9.5 點卡片的 ▶，t=22 按 `→`（跳轉 1 次），t=34 按 `Esc`。
- **使用者的程序：** 開始前看使用者 browse 的 log，在 Netflix 首頁，沒有播放。

| 項目 | 結果 | log |
|---|---|---|
| 首頁的 Pinot | PASS | `[catalog] pinot cache: read from models.graphql assignment`，`section=netflix ready title=Netflix rows=20`。`pinot failed` 0 行，`pinot errors` 0 行 |
| 卡片 ▶ 直接播放 | PASS | `card play id=81739044`、`play direct load ... kind=show`、`play pick season=1 episode=6 id=81739063 resume=true`、`play request ... direct=true`、`play start position ... start_s=2282 (bookmark)`、`loading hide reason=frame`。`page=details open` 0 行 |
| 預設音軌 | PASS | `[nfsource] audio default lang=ko index=0 native=yes`。stats `track=韓語 [原始]` |
| 跳轉 | PASS | `seek via=right target=2299.867 from=2289.867`，`seek lowres=on generation 2`，`seek first frame ... after 343 ms`，`seek lowres end generation 2: back to 1920x1080 ... 698.0 ms after the seek` |
| 結束與 license | PASS | t=34.462 `play end id=81739063 via=Esc license released ... release_ms=447`，`page=home back from play id=81739044 top=0`。`license request` 1 次。`E123`、`Quota`、`LEASE WARN` 0 行，`panic` 0 行，結束碼 0 |
| 主打區 | 未驗證 | `billboard service=netflix id=83143797`（可以播放的電影）。主打區是季或還沒上線的情況沒有遇到，`[catalog] billboard:` 0 行 |
