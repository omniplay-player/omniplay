# DEF-DSN-PROGRESS-400：真實帳號的 Disney+ 進度回報回 HTTP 400

lead 交接單 `wt/lead-build/triage-dsn-progress-400.md`。triage，2026-12-17。前次報告：`docs/triage/DEF-DSN-PROGRESS.md`（下稱「前次」）。

## 1. 結論

確定：

- 根因是本文格式。前次第 6 節把修正分成 2 步。第 1 步（網址的 `{condition}`、錯誤處理）已經合併，第 2 步（本文格式）還沒做。前次 6.1 節第 3 點已經寫：第 1 步合併後，400 可能仍然出現。
- v0.4.0-rc.1（`526e24b`）的 `event_body`（`src/disney_play.rs` 701 行）仍送 `{"events":[{"eventType":"playbackStarted",…}]}`。服務要的是 CloudEvents 信封的批次（第 2 節）。
- 服務回的錯誤碼是 `invalid-payload`，表示服務讀到了本文，但本文不符合格式。網址與 token 的錯誤不會回這個碼。
- 網頁用戶端的格式可以從公開的 JS 取得，不必播放（第 2 節）。

[不確定]：

- `data` 中哪些欄位是必填。SG 的註解寫：缺少一部分欄位時，服務回 200，但不儲存進度（`dsn/progress.py` 56 到 60 行）。
- `client.application` 的內容，與 `client.device` 的值（第 2.3 節）。
- 服務 session id 的來源（第 2.4 節的 `subject`）。

## 2. 網頁用戶端的格式（公開 JS，不需播放）

來源：

- `js-client-sdk-WPf8JOpi.js`（下稱 SDK）、`playback-session.js`（下稱 PS）。前次與 DEF-DSN-MULTIMAP 已取得。檔案只有 1 行，位置寫位元組位移。
- SDK 設定檔 `services.httpEnvelope.client.endpoints`。
- SG `slyguy.disney.plus` 0.20.34 的 `resources/lib/progress.py`，只當作結構的對照。它的值描述 Android TV，決定 56 不允許使用。

### 2.1 批次

SDK 位移 253138 附近（`sendEnvelopes`）：

```
{ "events": [信封, …], "client": fedContext }
```

- token 是目前的 token 時，網址的 `tokenState` 是 `fresh`，批次沒有 `accessToken`。omniplay 已經這樣做。
- 回應：200 成功，202 部分成功，500 不確定，其他是失敗（SDK 位移 253900 附近的 `generateHttpEnvelopeResponse`）。

### 2.2 信封

SDK 位移 634889（`MessageEnvelope` 的 JSON）：

| 欄位 | 型別 | 網頁的值 |
|---|---|---|
| `id` | 字串 | 新的 UUID |
| `time` | 字串 | ISO 8601（`toISOString()`） |
| `type` | 字串 | 事件的 URN（2.5 節） |
| `source` | 字串 | `urn:dss:source:sdk:javascript:<deviceProfile>:<applicationRuntime>`（SDK 位移 868734）。omniplay 的值是 `urn:dss:source:sdk:javascript:linux:chrome`（`disney_auth.rs` 59、60 行） |
| `data` | 物件 | 2.6 節 |
| `datacontenttype` | 字串 | `application/json;charset=utf-8`（SDK 位移 277400 附近） |
| `schemaurl` | 字串 | 選填。SG 填 schema 網址 |
| `subject` | 字串或 null | 2.4 節 |

### 2.3 `client`（fedContext）

SDK 位移 868734：`{application, device, sdk}`。

| 區塊 | 欄位 | omniplay 可以用的值 |
|---|---|---|
| `sdk` | `version` | `SDK_VERSION`（`36.0.8`） |
| `sdk` | `platform` | `PLATFORM`（`javascript/linux/chrome`），和 `X-BAMSDK-Platform` 相同 |
| `sdk` | `clientId` | `WebClient.client_id` |
| `sdk` | `deviceFamily` | `browser` |
| `device` | `os`、`model`、`brand`、`modelFamily`、`platformId`、`manufacturer`、`operatingSystem`、`operatingSystemVersion` | `platformId` 是設定檔的 `commonValues.platformId`（`browser`）。其他是瀏覽器的屬性，沒有時 SDK 填 `n/a`。[不確定] Chrome on Linux 的實際值 |
| `application` | [不確定] | 網頁 App 啟動時傳入（SDK 位移 866723 的 `application`），不在已取得的 JS 中。SG 填 `id` 與 `version` |

### 2.4 `subject`

SDK 位移 598057（`createMessageSubject`）：`sessionId=<服務的 session id>,profileId=<設定檔 id>`，用逗號連接。SG 相同。

- session id 是服務的裝置 session，不是 `playbackSessionId`。SDK 從 `getInfo()` 取得。[不確定] omniplay 現在有沒有這個值。swe 先查 `disney_auth` 的 session 資料與 token 回應。

### 2.5 事件的對照

PS 位移 2119000 附近（`LI`）。`startupActivity` 與 `playbackActivity` 的值取自 PS 位移 1231045、1232914。

| omniplay 的事件（`EV_*`） | `type` | `data` 的主要欄位 |
|---|---|---|
| 開始 | `urn:dss:event:client:playback:startup:v1` | `startupActivity`：`requested`、`fetched`、`ready` 等 |
| 開始 | `urn:dss:event:client:playback:event:v1` | `playbackActivity: started`，`cause` |
| 暫停 | 同上 | `playbackActivity: paused` |
| 繼續 | 同上 | `playbackActivity: resumed` |
| 結束 | 同上 | `playbackActivity: ended` |
| 每 30 秒 | `urn:dss:event:client:playback:heartbeat:v1` | `sampleType: periodic`，`playheadPosition`（毫秒），`playbackState` |

### 2.6 `data` 的欄位

網頁的 3 種 `data` 由 PS 的 3 個函式組成。欄位名稱的完整清單：

- heartbeat（PS 位移 2102920，`LE`）：`actionInfoBlock acquiredSourceId activitySessionId adInsertionType adPlayheadPosition adPodData adPodPlacement adSessionId adSlotData artificialDelay artificialDelayDuration audioBitrate bufferSegmentDuration cdnName clientGroupIds containsSmashed contentKeys cpSessionId cpVideoIndex cpuPercentage experiments experimentKeys freeMemory hasAds hasDisclaimers hasNetworkBumpers hasPromos hasSlugs hasTuneInCards interactionId isLiveEdge isRecording liveLatencyAmount localMedia maxAllowedVideoBitrate maxAttainedBitrate mediaBytesDownloaded mediaDownloadTotalCount mediaDownloadTotalTime mediaFetchSucceeded mediaTitle monotonicTimestamp networkType pageViewId playbackLocation periodType partner pboVersion playbackDuration playbackInfoBlock playbackIntent playbackMode playbackSessionId playbackState playheadPosition playlistAudioTrackType playlistAudioChannels playlistAudioCodec playlistAudioLanguage playlistAudioName playlistSubtitleLanguage playlistSubtitleName playlistTimedTextTrackType preloaded presentationType productType programBoundaryInfoBlock sampleType segmentPosition serverGroupIds subscriptionId subscriptionType subtitleVisibility totalVst videoAverageBitrate videoBitrate videoPlayerName videoPlayerVersion`
- event（PS 位移 2098975 到 2102920）：和 heartbeat 大致相同，另有 `cause`、`playbackActivity`、`entityId`、`streamUrl`、`maxContentResolution` 等 `max*`、`cdn*`。
- startup（PS 位移 2094061 到 2098975）：另有 `startupActivity`、`requestedStartTime`、`playbackUrl`、`streamVariants`、`playbackScenario`。

SG 送的欄位是上面的子集，SG 註解寫這組欄位會儲存進度。網頁的欄位多出 QoE 統計（例如 `cpuPercentage`、`freeMemory`），這些不影響進度。

## 3. 為什麼網頁版觀察沒有成功

qa 的 3 次都轉回首頁，沒有播放（`docs/qa/DEF-DSN-PROGRESS.md`「網頁版比較」）。

- 網頁的播放頁（`PlayPage-CNHEu7Z5.js`）用網址中的 `deeplinkId` 呼叫 `getDeeplink`，取得 `playbackAction` 與 `availId`。omniplay 的 `entity-<uuid>` 是詳細頁的 page id，播放頁不一定接受。[不確定] 轉回首頁的原因。
- qa 看到 `ws` 56 個、`http` 60 個。網頁 SDK 優先用 WebSocket 送事件（`socket` 服務），HTTP 的 `envelope/v2` 是備用。所以網頁版的進度事件大多在 WebSocket frame 中。只看 HTTP 會找不到。

## 4. 修正交接單（交 lead 派工）

**Background:** 前次第 6.2 節的第 2 步。格式取自本報告第 2 節。

**Scope:** `src/disney_play.rs`（含測試）。要讀 session id 時，可能要改 `src/disney_auth.rs`，先向 lead 說明。

**Steps:**

1. `EV_*` 改成第 2.5 節的對照。`event_body` 改成產生信封批次（2.1、2.2 節）：
   - `id` 用新的 UUID，`time` 用 ISO 8601。
   - `source` 用 `urn:dss:source:sdk:javascript:linux:chrome`，用 `disney_auth` 的常數串接，不另寫字串。
   - `datacontenttype` 用 `application/json;charset=utf-8`。
2. `client` 照 2.3 節。`sdk` 用 `disney_auth` 現有的常數與 client id。`device` 的未知值填 `n/a`。`application` 填 `{"id": <網頁 App 的名稱>, "version": WebClient.app_version}`，名稱標 `[不確定]`。
3. `subject` 照 2.4 節。拿不到服務的 session id 時，只送 `profileId=<id>`，並在 log 寫 1 次 `subject without sessionId`。
4. 開始時送 1 批：startup 的 `requested`、`ready`，event 的 `started`，heartbeat 1 個。暫停、繼續、結束送 event。每 30 秒送 heartbeat。
5. `data` 送 SG 那組欄位的名稱（第 2.6 節的子集）。值用 omniplay 實際的值，或中性的值（`0`、`false`、`unknown`、空陣列）。不用 SG 的 Android 值（`videoPlayerName` 等）。網頁的播放器名稱不確定時，填 `unknown`。
6. 新增診斷功能：設環境變數 `NFVIEW_DSN_PROGRESS_VALIDATE=1` 時，第 1 批也 POST 到設定檔的 `validate` 端點（`https://disney.api.edge.bamgrid.com/validate/envelope/v2`，網頁 SDK 的 `ValidationBuffer` 也用它）。log 只寫 HTTP 狀態碼，與回應中的錯誤碼和欄位路徑。不寫值、不寫本文。
7. 不改 log 減量與錯誤處理（前次第 1 步）。

**硬界線：** 只改請求格式。不宣稱其他裝置或作業系統（決定 56）。不寫 token、cookie、session id 到 log。

**Acceptance Criteria:**

1. 單元測試：`event_body` 的輸出有 `events` 與 `client`。每個信封有 `id`、`time`、`type`、`source`、`data`、`datacontenttype`、`subject`。`type` 是第 2.5 節的 URN。
2. 單元測試：`source` 與 `client.sdk` 等於 `disney_auth` 的常數。本文沒有 `Android`、`SHIELD`、`com.disney.disneyplus` 字樣。
3. 單元測試：開始、暫停、繼續、結束、heartbeat 的順序與 `playbackActivity`、`sampleType` 的值。
4. 單元測試：`NFVIEW_DSN_PROGRESS_VALIDATE=1` 時多 1 個 POST 到 `validate`，log 沒有 token 與本文。
5. 帳號實測（qa）：播 3 分鐘，加 `NFVIEW_DSN_PROGRESS_VALIDATE=1`。`[disney] progress playbackStarted sent` 出現，HTTP 400 的行 0 筆。
6. 帳號實測（qa）：播到 5 分鐘停止。10 分鐘後，網頁版的「繼續觀看」有這部片，位置差不到 60 秒。

**一行試播：**

```
cargo test --release --lib disney_play
```

（`--fake` 不送進度回報，所以用單元測試。帳號實測由 qa 做。）

## 5. 要用帳號觀察的項目（交 lead，修正後仍失敗時才做）

先用第 4 節第 6 步的 `validate` 診斷，不需要網頁版。仍然不夠時，qa 照下面的方法觀察網頁版：

1. 開始播放：從網頁版首頁點片子的卡片，進詳細頁，再按「播放」。不要直接開 `/play/` 網址。記錄播放頁網址的形狀（去掉 id），與詳細頁網址的 id 是否相同。
2. 確認播放：找得到 `<video>`，`currentTime` 在增加。30 秒內沒有就停止。
3. 擷取 WebSocket 的 frame 與 HTTP 的 `envelope/v2`。只取 `type` 是 `urn:dss:event:client:playback:` 開頭的信封。
4. 只記：信封的欄位名稱，`client` 的欄位名稱與型別，heartbeat 與 event 的 `data` 欄位名稱與型別。另外記 `client.sdk.platform`、`client.device.os`、`client.device.platformId`、`client.application` 的欄位名稱。值只記 `videoPlayerName`、`playbackState`、`sampleType`、`playbackActivity` 這 4 個。
5. 自我掃描照 R-UXNAV（`eyJ`、`Bearer`、`@`、`http`、`psid=`、`hmac=`、UUID）。命中時不寫檔，只印「樣式名稱 @ 欄位路徑」。`subject` 一定含 id，所以只記「有 `sessionId`、`profileId` 2 段」，不擷取值。

## 6. 驗收 6 不確定與 validate 403（2026-12-17）

lead 交接單 `wt/lead-build/triage-prog400-acc6.md`。來源：`docs/qa/DEF-DSN-PROGRESS-400.md`（qa，main `f88be48`）。只查程式、公開 JS 與 SG 原始碼。沒有播放，沒有送帳號請求。

### 6.1 結論

- `sent` 表示 HTTP 200。11 個批次都是 200，沒有 202（6.2 節）。不過 200 不代表服務儲存了進度。
- validate 的 403 是正常的。網頁 SDK 只在開發診斷功能開啟時才用這個端點，一般帳號沒有權限（6.3 節）。建議移除 `NFVIEW_DSN_PROGRESS_VALIDATE`。
- 進度沒有出現，最可能的原因是 `data` 少了 4 個識別播放內容的欄位：`entityId`、`actionInfoBlock`、`playbackInfoBlock`、`subscriptionId`。網頁版與 SG 都送這 4 個欄位，omniplay 1 個都沒有送（6.4 節）。**[不確定]** 要用修正後的實測確認。
- 不用切換網頁版的設定檔。可以在 omniplay 內用同一個設定檔確認（6.5 節）。
- 修正交接單在 6.6 節。

### 6.2 `sent` 的回應碼

- `Account::send_event`（`src/disney_play.rs` 767 到 784 行）只在 `status == 200` 時回傳成功。其他狀態碼（含 202）都是 `ProgressFailure::Http`，log 會有 `[disney] progress: HTTP <碼>, error code <碼>` 與 `not sent`。
- qa 的 log 是 `sent` 11 次，沒有 `HTTP` 行。所以 11 個批次都是 200。
- SDK 的判讀見 `js-client-sdk` 位移 253918 的 `generateHttpEnvelopeResponse`。200 是 `success`。202 是 `partial`，回應本文是服務拒絕的事件清單 `failAcks`，每筆有 `eventId` 與 `status`。500 是 `inconclusive`，其他是失敗。
- 結論：沒有部分拒絕，log 的資訊已經足夠判斷。但 SG 的註解寫：欄位不齊時，服務回 200，但不儲存進度（`progress.py` 56 到 60 行）。所以 200 不能證明進度已儲存。
- 202 的 log 可以改善：現在的 `error code` 取不到 `failAcks` 的內容。修正時改成 `HTTP 202, rejected <數量>: <status 清單>`（6.6 節第 7 步）。

### 6.3 validate 的 403 `not-entitled`

- 網頁 SDK 用 `ValidationBuffer`（位移 281694）送 validate。它只在 `isValidationEnabled()` 為真時使用（位移 301571）。
- 只有 `SDK.DiagnosticsApi.enable(glimpseValidation | qoeValidation)` 會開啟它（位移 858700 到 859533）。這是開發診斷的 API，預設關閉。一般的網頁版不呼叫 validate 端點。
- `not-entitled` 在 SDK 的錯誤表中對應 HTTP 403（位移 101266）。表示這個帳號沒有用診斷端點的權限。
- 結論：403 是正常結果，和本文格式無關。這個診斷對一般帳號不會有結果。
- 建議：移除 `NFVIEW_DSN_PROGRESS_VALIDATE`、`validate_event`、`validate_line` 與 `PlayEndpoints::validate`（6.6 節第 6 步）。

### 6.4 進度沒有出現的可能原因

依可能性排序：

| 排序 | 原因 | 根據 |
|---|---|---|
| 1 | `data` 少了識別播放內容的欄位 | 見下表 |
| 2 | 部分值和網頁版不同（`pboVersion`、`mediaTitle`、`contentDurationMs`、`experiments`） | SG 註解寫值不重要，只看欄位有沒有。所以可能性較低 |
| 3 | `subject` 沒有 `sessionId` | qa 報告沒有寫 log 中有沒有 `subject without sessionId`。qa 可以從原始 log 查（6.5 節第 1 項） |
| 4 | 開始時的 startup 事件太少 | omniplay 送 `requested`、`ready` 2 個，SG 送 9 個。網頁版也送多個。可能性低 |
| 5 | 更新延遲 | SG 註解寫：欄位齊全時「立刻儲存」。qa 在 10 分鐘後確認，所以可能性低 |
| 6 | 排序 | omniplay 的 `browse` 只印「繼續收看」排的前 5 個（`src/browse.rs` 1647 行）。這部片可能在第 6 個以後。可能性低，但可以從 qa 的原始資料確認（6.5 節第 2 項） |

事件種類與 `type` 和網頁版相同（第 2.5 節），不是原因。

`data` 欄位的比對（網頁版：PS 的欄位清單，第 2.6 節。SG：`progress.py` 的 `_OPTIONAL`）：

| 欄位 | 網頁版 | SG | omniplay | 網頁版的來源 |
|---|---|---|---|---|
| `entityId` | event、startup 有 | 有 | 沒有 | `contentMetadata.entityId`。SG 用播放的 `deeplinkId` |
| `actionInfoBlock` | 3 種都有 | 有 | 沒有 | `playbackSessionMetadata.actionInfoBlock`。SG 用 `getDeeplink` 的播放動作的 `options[].infoBlock` |
| `playbackInfoBlock` | 3 種都有 | 有 | 沒有 | SG 用 `mediaPayload` 回應的 `tracking.qoe.playbackInfoBlock` |
| `subscriptionId` | 3 種都有 | 有 | 沒有 | SG 用帳號的訂閱查詢（`api.py` 594 到 620 行），取 `isEntitled` 的訂閱 id |
| `pboVersion` | 有 | `tracking.qoe.pboVersion`，沒有時 7 | 固定 0 | |
| `mediaTitle` | 有 | 播放動作的 `internalTitle` | `unknown` | |
| `contentDurationMs` | 有 | 片長 | 0 | |
| `schemaurl`（信封） | 選填 | 有 | 沒有 | |

- SG 的註解（`progress.py` 22 到 24 行）：大部分 QoE 欄位不需要，「識別播放的欄位」才是儲存進度需要的。SG 的 `_OPTIONAL` 就是上表的前 4 個（另有 `fguid`，網頁版的事件沒有）。
- 第 4 節的交接單照 SG 的 `_STATIC` 那組欄位實作，沒有 `_OPTIONAL`。原因是當時以為這幾個欄位是選填。這是本 triage 前次報告的遺漏。
- 這 4 個欄位中，3 個的值已經在 omniplay 收到的回應中（`getDeeplink` 與 `mediaPayload`），不用新的請求。只有 `subscriptionId` 要多 1 個帳號查詢。

### 6.5 確認方法（不切換網頁版的設定檔）

現在就可以做（qa，只讀 qa 已有的原始資料，不用帳號）：

1. `prog400/play.log` 有沒有 `subject without sessionId` 或 `subject without profileId`。
2. `prog400/b.log` 或 `cw-after.json`：設定檔 #2 的「繼續收看」排的 43 個中，有沒有這部片的 id。只寫有或沒有、第幾個。

修正後的實測（6.6 節第 8 步加 1 行 log）：

- 播放結束後，omniplay 用同一個 token 與設定檔，向 `getUserState`（`docs/disney/research.md` 407 行）讀這部片的進度。log 只寫 `progressPercentage` 與 `secondsRemaining` 的數值。
- 同一個程序、同一個設定檔，所以不會有「網頁版是不是同一個設定檔」的問題。
- 再用 `browse` 讀設定檔 #2 的「繼續收看」排，確認這部片出現。

網頁版只在下列情況需要切到設定檔 #2，由 lead 決定（決定 103）：

- `getUserState` 有進度，但「繼續收看」排沒有這部片。這時要比對網頁版的顯示，才能判斷是服務的排序規則，還是 omniplay 的讀取。

### 6.6 修正交接單：DEF-DSN-PROGRESS-400 補欄位

**Background:** 6.4 節。

**Scope:** `src/disney_play.rs`（含測試與 `tests/fixtures/disney/` 的假回應）。`subscriptionId` 的查詢放在 `src/disney_auth.rs` 時，先向 lead 說明。

**Steps:**

1. `resource_id` 同時取回播放動作的 `options[]` 中第 1 個非空的 `infoBlock`，與 `internalTitle`。**[不確定]** 欄位位置照 SG（`plugin.py` 903 到 907 行）。沒有時記 1 行 `progress field actionInfoBlock missing`。
2. `master_url` 同時取回 `mediaPayload` 回應的 `tracking.qoe.playbackInfoBlock` 與 `tracking.qoe.pboVersion`。沒有時記 1 行 `progress field playbackInfoBlock missing`。
3. `ProgressContext` 加 `entity_id`（播放的 `deeplinkId`）、`action_info`、`playback_info`、`subscription_id`、`pbo_version`、`media_title`。`base_data` 在值不是空的時候加入 `entityId`、`actionInfoBlock`、`playbackInfoBlock`、`subscriptionId`。`pboVersion` 用回應的值，沒有時 0。`mediaTitle` 用 `internalTitle`，沒有時 `unknown`。
4. `subscriptionId`：用帳號 GraphQL 查詢取 `isEntitled` 為真的訂閱 id，每個程序 1 次。**[不確定]** 網頁版的查詢文字。照 SG 的 `SubscriptionQuery`（`me.identity.subscriber.subscriptions`）。失敗時不送這個欄位，記 1 行 `progress field subscriptionId missing`，播放照常。
5. 開始時的 startup 事件改成 SG 的 9 個 `startupActivity`（`progress.py` 32、33 行）。
6. 移除 validate 診斷（6.3 節）：`VALIDATE_ENV`、`validate_enabled`、`validate_event`、`validate_line`、`PlayEndpoints::validate` 與它們的測試、`docs/usage.md` 的說明（有的話）。
7. 202 的 log：`[disney] progress: HTTP 202, rejected <數量>: <status 清單>`。只寫 `status` 字串，不寫 `eventId`。
8. 診斷 log：
   - 開始時 1 行：`[disney] progress fields: entityId=<yes|no> actionInfoBlock=<yes|no> playbackInfoBlock=<yes|no> subscriptionId=<yes|no> subject sessionId=<yes|no> profileId=<yes|no>`。只寫 yes 或 no。
   - `playbackEnded` 送出後 1 行：`[disney] progress userstate: progressPercentage=<數值> secondsRemaining=<數值>`，或 `no state`、`not read (<原因>)`。用 `getUserState`（設定檔的 `explore` 端點）讀這部片。**[不確定]** 這部片的 `pid` 的位置。先找已讀的 `getPage`、`getDeeplink` 回應中的 `personalization.pid`。找不到時記 `not read (no pid)`，不另外請求。

**硬界線：** 不送其他裝置或作業系統的值（決定 56）。不用 SG 的 Android 值。log 不寫 id、token、infoBlock 的內容、本文。

**Acceptance Criteria:**

1. 單元測試：假回應有 `infoBlock`、`playbackInfoBlock` 時，3 種事件的 `data` 都有 `entityId`、`actionInfoBlock`、`playbackInfoBlock`。沒有時，這些欄位不出現，也不是空字串。
2. 單元測試：開始的批次有 9 個 startup、1 個 event `started`、1 個 heartbeat。
3. 單元測試：202 回應的 log 有 `rejected` 與 status，沒有 `eventId`。
4. 單元測試：沒有 `NFVIEW_DSN_PROGRESS_VALIDATE`，也沒有 validate 的請求。
5. 單元測試：`progress fields` 與 `progress userstate` 行沒有 id 與 infoBlock 的內容。
6. qa 帳號實測：從 0 秒開始，播 5 分鐘後按 `Q`。
   - `progress fields` 行的 6 項都是 `yes`。
   - `progress userstate` 的 `secondsRemaining` 約等於片長減 300 秒，差不到 60 秒。
   - 10 分鐘內，omniplay `browse` 的設定檔 #2「繼續收看」排有這部片。
7. 結果不符時（`userstate` 是 `no state`），交 triage 查。不切換網頁版的設定檔，除非 lead 決定。

**一行試播：**

```
cargo test --release --lib disney_play
```

### 6.7 qa 追加資料的判讀（e93cffb）

來源：`docs/qa/DEF-DSN-PROGRESS-400.md` 的「追加：triage 6.5 節第 1、2 項」。

- 第 1 項：`subject without` 是 0 行，所以 `subject` 有 `sessionId` 與 `profileId`。6.4 節的第 3 個原因排除。
- 第 2 項：不能判定。原因有 2 個：
  - `browse` 只印前 5 個 id。
  - 播放用的是 `/play/` 的 deeplink id，「繼續收看」排的是 `entity-` id，2 種 id 不能直接比對。
- 結論不變：最可能的原因仍是 6.4 節的第 1 個（少了 4 個識別欄位）。6.6 節的交接單照舊派工。

6.6 節驗收 6 的補充（避免 id 不同的問題）：

1. qa 用 1 部電影，不用影集。原因：影集在「繼續收看」排只有 1 張影集卡片，沒有各集。用 `entity-` 的詳細頁網址開始播放（`https://www.disneyplus.com/browse/entity-<uuid>`），不用 `/play/` 網址。omniplay 會從詳細頁取得播放動作（`deeplink_id`），所以 2 種 id 都屬於同一部片。
2. 主要的判定用 `progress userstate` 行。它讀的就是這部片，不用比對 id。
3. 「繼續收看」排只當作輔助：這部片的 `entity-` id 在前 5 個時記 PASS。不在前 5 個時記「未判定」，不算 FAIL。

### 6.8 Redo 實測的判讀（2026-12-17）

來源：`docs/qa/DEF-DSN-PROGRESS-400.md` 的「Redo」段（main `26fdcac`）。

- 6.4 節的根因確定：補上 4 個識別欄位後，`getUserState` 有這部片的進度，「繼續收看」排的第 1 個是這部片。改前 2 項都沒有。
- 儲存的位置是 270.4 秒，停止的位置是 300 秒，差 29.6 秒。這和 heartbeat 的間隔（30 秒）相同。所以服務很可能只用 heartbeat 的 `playheadPosition`，不用 `ended` 事件的位置。**[不確定]**
- 驗收的門檻是 60 秒，所以不算缺陷。要讓位置更準時，可以在暫停與結束時多送 1 個 heartbeat。網頁版 SDK 有 `sampleType` 不是 `periodic` 的 heartbeat（例如 `responsive`、`state`），但送出的時機沒有查。交 lead 決定是否另開改善任務。
