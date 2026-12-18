# qa 報告：DEF-NF-PINOT-NOCACHE 驗收 5（TD-NF-HOME-PINOT 驗收 6 重做）

- **Issue：** #354（PR #359）
- **合併 commit：** `022c9d76`。執行檔：用 `git archive` 取出後 build，31267280 bytes，和 platform 的報告相同。sha256 開頭 `d5e9222434f960a6`。
- **日期：** 2026-12-18 19:32～19:39
- **租約：** `NF-PINOT-REDO`（lead 發，19:30～20:04）。`omniplay` 的指令都在同 1 次 `tools/nflease.py run` 內執行。omniplay 沒有播放。19:39 歸還。
- **網頁版：** lead 開的測試瀏覽器（CDP `127.0.0.1:9336`，無頭，`--mute-audio`）。
  - W1 出現設定檔選擇畫面，照 lead 的規則點 #2 1 次。W2 與之後的頁面沒有出現選擇畫面。
  - 捲動只用 `window.scrollBy`。
  - 結束時回到 `about:blank`。
- **記錄：** 只記排名稱、片子 id、欄位名稱、數字、cookie 名稱。排名稱中的設定檔名稱寫成 `<設定檔>`。沒有截圖。

## 結果

- **TD-NF-HOME-PINOT 驗收 6：FAIL。** Pinot 仍然沒有用到，首頁的排仍然是 `loco` 的排。
- **Pinot 的失敗種類：** `profile gate`。`catalog home` 與 `browse` 都一樣：

```
[catalog] pinot start page: profile gate; reading /browse again
[catalog] pinot failed: profile gate; using loco
```

- **注意：** 第 32 項的觀察（見下方）顯示，網頁版的選擇畫面也有 Pinot 的快取，HTML 也有判斷字串 `profile-gate`。所以 `profile gate` 這個種類不能證明「選擇畫面沒有快取」的推論 **[不確定]**。

## 步驟與數值

| 步驟 | 時間 | 結果 |
|---|---|---|
| 1. W1：網頁版開 `/browse`，點 #2，捲動後讀排名稱 | 19:32:42 | 見下表。第 5 排沒有讀到排名稱 |
| 2. O1：`omniplay catalog home 10 1` | 19:32:56 | 結束碼 0。`pinot start page: profile gate` 後再讀 1 次，`pinot failed: profile gate; using loco`。10 排，有 `context` |
| 3. W2：網頁版重新開首頁，讀排名稱 | 19:34:16（W1 後 94 秒） | 見下表 |
| 4. `omniplay browse`：首頁與「我的清單」頁，不播放 | 19:34:43 | 結束碼 0。`profile #2: already current, no request`。Pinot 的 2 行同 O1。Netflix 首頁 `rows=20`。「我的清單」頁 `service=netflix rows=1` |

| 排 | W1 | W2 | O1 | O1 的 `context` |
|---|---|---|---|---|
| 1 | 因為您觀賞過《兒子的戰爭》 | 同 W1 | 接下來就看這部 | `popularTitles` |
| 2 | `<設定檔>`，請繼續觀賞 | 同 W1 | `<設定檔>`，請繼續觀賞 | `continueWatching` |
| 3 | 重新回味 | 同 W1 | 韓國另類幽默喜劇節目 | `genre` |
| 4 | 因為您觀賞過《薛西弗斯的神話》 | 同 W1 | 亞洲友情相關電視戲劇 | `genre` |
| 5 | （沒有名稱） | （沒有名稱） | 因為您觀賞過《遭到流放的轉生重騎士憑藉遊戲知識大開無雙》 | `similars` |
| 6 | 接下來就看這部 | 同 W1 | 因為您觀賞過《薛西弗斯的神話》 | `similars` |
| 7 | 來自世界各地的超殺喜劇 | 同 W1 | 重新回味 | `watchAgain` |
| 8 | 室友同樂夜首選 | 國際不凡小人物電視戲劇 | 因為您觀賞過《重生：最後的英雄》 | `similars` |
| 9 | 快速致富？ | 法律與失序 | 值得狂嗑的韓國節目 | `genre` |
| 10 | Netflix 最新作品 | 同 W1 | Netflix 最新作品 | `newThisWeek` |

| 項目 | 判定 | 證據 |
|---|---|---|
| W1 與 O1 相同的排名稱數 ≥ W1 與 W2 相同的數 | FAIL | W1 與 O1：5 個（接下來就看這部、`<設定檔>`，請繼續觀賞、重新回味、薛西弗斯的神話、Netflix 最新作品）。W1 與 W2：7 個（沒有名稱的第 5 排不算）。只有順序不同的排也算相同 |
| `pinot failed` | 出現 | 種類 `profile gate`。`catalog home` 1 次，`browse` 1 次。2 個指令都先印 `pinot start page: profile gate; reading /browse again` |
| 「我的清單」頁 | 有片子 | Netflix 排 `rows=1` |
| license | 沒有新的 | omniplay 沒有播放。log 的 `license`、`E123`、`Quota`、`LEASE` 都是 0 行 |

- `browse` 同時讀了 Disney+ 的首頁與「我的清單」（`services netflix,disney`）。這是 `browse` 原本的行為。沒有播放。這時使用者在 `w1A:pBV` 暫停 Disney+。

## NF-OBS-NEXT 第 32 項：設定檔選擇畫面

做在 W1。點 #2 之前讀選擇畫面，點了以後記錄請求。

### (1) 選擇畫面的 `reactContext.models` 與畫面元素

| 項目 | 選擇畫面（點 #2 之前） | 點 #2 之後 |
|---|---|---|
| `models` 的鍵 | 32 個，含 `profileGateState`、`graphql` | 和點之前相同 |
| `models.graphql` 的鍵 | `data` | `data` |
| `graphql.data` | 物件，383 個鍵 | 物件，383 個鍵 |
| `ROOT_QUERY` 的鍵 | `__typename`、`genres`、`account`、`currentProfile`、`notifications`、`pinotBrowsePage` | 相同 |

- `models` 的 32 個鍵：`esnAccessor`、`abContext`、`serverDefs`、`requestHeaders`、`browserInfo`、`uiTracking`、`memberContext`、`geo`、`ab`、`userInfo`、`interstitialModel`、`truths`、`inapp`、`abProperties`、`ntlShadowLoggingGate`、`assetHosts`、`showCookieDisclosure`、`octoberSkyProperties`、`akiraBrowserCheck`、`profileGateState`、`pageProperties`、`services`、`consolidatedLogging`、`evidon`、`playerModel`、`footerContent`、`adtech`、`fastProps`、`i18nStrings`、`clcsChunkCollector`、`clEventQueue`、`graphql`。
- 網址的路徑：點之前與點之後都是 `/browse`。
- 選擇畫面的 `data-uia`：`profile-gate-screen`、`profile-selector`、`profile-selector+…`、`profile-gate-screen+…`（`+` 之後省略）。
- 選擇畫面的 class 名稱都是 `default-ltr-…-cache-…`、`hcw-ltr-…` 這類產生的名稱，沒有 `profile`、`gate` 字樣。
- `/browse` 文件的原始 HTML（CDP `Network.getResponseBody`，只檢查字串有沒有出現，HTML 沒有存檔）：

| 字串 | 原始 HTML | 頁面的 DOM |
|---|---|---|
| `profile-gate`（PR #359 的判斷字串） | 有 | 有 |
| `list-profiles` | 沒有 | 沒有 |
| `ProfilesGate` | 沒有 | 沒有 |
| `reactContext` | 有 | — |
| `ROOT_QUERY` | 有 | — |
| `pinotBrowsePage` | 有 | — |
| `"graphql"`（含雙引號） | 沒有 | — |

- HTML 長度 827556。`"graphql"` 沒有出現，可能是 JS 跳脫的寫法（例如 `\x22`），qa 沒有確認 **[不確定]**。

### (2) 點設定檔時送的請求

- 點 #2 到首頁出現：500 ms。
- 點之前（載入選擇畫面時）：`POST /graphql`，`operationName` 是 `CLCSInterstitialProfileGate`。
- 點了以後 `www.netflix.com` 的請求：

| 請求 | 次數 |
|---|---|
| `POST /log/www/1` | 2 |
| `POST /graphql` `CLCSInterstitialLolomo` | 1 |
| `POST /graphql` `DetailModal` | 1 |
| `POST /graphql` `MiniModalQuery` | 7 |
| `POST /nq/msl_v1/nrdjs/pbo_tokens/%5E1.0.0/router` | 1 |
| `POST /msl/playapi/cadmium/licensedmanifest/1` | 2 |

- 路徑或 `operationName` 含 `profile`、`switch` 的請求，點了以後是 0 個。`/api/shakti/mre/profiles/switch` 沒有出現。
- 網頁版點設定檔時，沒有送切換設定檔的請求。點 #2 選的設定檔和 omniplay 用的相同（#2）。

### (3) `Set-Cookie`

- 只記 cookie 名稱，沒有記值。

| 回應 | `Set-Cookie` 的名稱 |
|---|---|
| `GET /browse`（文件，點之前） | `pas`、`netflix-sans-normal-3-loaded`、`netflix-sans-bold-3-loaded`、`profilesNewSession` |
| 點了以後 `www.netflix.com` 的回應 | 沒有 |
| 點了以後 `*.prod.ftl.netflix.com` 的 `GET /probnik/pulse` | `nfvdid` |

- **[不確定]** `profilesNewSession` 的名稱看起來和選擇畫面有關。它在選擇畫面那次的 `/browse` 回應中設定，不是在點設定檔時設定。

## NF-OBS-NEXT 第 27 項 (4)：「我的清單」排用哪個欄位

- 方式：W1 捲動時的 `FetchMoreSections` 回應。6 次回應，41 個區塊。每個區塊記 `displayString`、`__typename` 與不含數字的字串欄位。含數字的欄位只記長度。
- 「我的口袋名單」是第 23 個區塊。
- 它和其他區塊的型別都相同：

| 欄位 | 「我的口袋名單」 | 其他區塊 |
|---|---|---|
| `__typename` | `PinotCarouselSection` | 41 個都相同 |
| `sectionTreatment.__typename` | `PinotStandardSectionTreatment` | 41 個都相同 |
| 第 1 個項目的 `__typename` | `PinotStandardBoxshotEntityTreatment` | 排名排是 `PinotRankedBoxshotEntityTreatment`，「從第 1 集就讓人欲罷不能」是 `PinotCuratedStandardEpisodicEntityTreatment`，其他相同 |
| `entities.totalCount` | 9 | — |
| `_id`、`id`、`loggingData.sectionLoggingId` | 含數字的字串（長度 268、164、164） | 長度相同 |
| `loggingData.trackId` | 數字 | 每排不同 |

- 結論：型別欄位分不出「我的清單」排。能分出的只有 `displayString`（顯示的文字），或 `id`、`sectionLoggingId` 的內容。`id` 的內容 qa 沒有記，裡面有沒有可以辨識的種類 **[不確定]**。

## 原始資料

- qa scratchpad 的 `nfa/web_gate.mjs`、`pr/run.sh`、`pr/w1.json`、`pr/w2.json`、`pr/o1.txt`、`pr/o1.err`、`pr/b.log`（本機，沒有 commit）。
