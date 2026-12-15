# DEF-DSN-DEEPLINK：Disney+ 網址的 getDeeplink 回 400

issue #182。triage，2026-12-15。

## 1. 結論

- 根因：`src/disney_play.rs` 的 `REF_PLAY` 是 `playbackId`。`getDeeplink` 不接受這個 `refIdType`，所以回 `invalid-request`。
- 網頁版用 `/play/<UUID>` 的 UUID 當 `refId`，`refIdType` 是 `deeplinkId`，`action` 是 `playback`。UUID 不加 `entity-`。
- `contextId` 不需要。網頁版不把它送給 `getDeeplink`。

## 2. 調查範圍

- 只看公開 JS，沒有送帳號請求，沒有讀 `~/.config/omniplay/`。
- 來源：`https://www.disneyplus.com/home` 的程式（`bap`，build `ac4ae4da_bap`）。檔案：
  - `clientEntry-DqQ-OCm_.js`：路由、`getDeeplink` 的查詢。
  - `App-ze6aDdlQ.js`：播放器的頁面。
  - `js-client-sdk-WPf8JOpi.js`：BAM SDK 的 `refIdType` 列舉。
- 對照：`docs/disney/research.md` 2.2 節、`src/disney_play.rs`（2f8d365）。

## 3. 證據

### 3.1 `refIdType` 的合法值

BAM SDK 的列舉只有這 7 個值：

| 值 |
|---|
| `encodedSeriesId` |
| `encodedFamilyId` |
| `deeplinkId` |
| `episodeContentId` |
| `evaEpisodeEntityId` |
| `dmcContentId` |
| `channelId` |

列舉沒有 `playbackId`。`playbackId` 是 `mediaPayload` 請求本文的欄位名稱（research 2.2 的表），不是 `refIdType` 的值。D1-PLAY 的常數把這 2 個名稱弄混了。原始碼也標了 `[不確定]`。

### 3.2 網頁版怎麼產生 `/play/` 網址

播放器開始播放時，用播放動作的 `deeplinkId` 組網址：

```
t.navigate({pathname:`${Ze.play}/${r.deeplinkId}`,search:h.toString()})
```

`h` 只在有 `contextId` 時加入 `contextId` 參數。`r` 是 `getDeeplink` 回應中 `type` 為 `playback` 的動作，欄位有 `resourceId`、`availId`、`deeplinkId`、`contentType`。

### 3.3 網頁版怎麼讀 `/play/` 網址

1. 路由函式取路徑的第 3 段當 `deeplinkId`：`if(e.startsWith(`${U.play}/`))return{type:"play",deeplinkId:Bi(e)}`。
2. 預先載入與播放器都這樣查：`ip({refId:e,refIdType:"deeplinkId"})`、`R5({action:playback,refId:e,refIdType:"deeplinkId",contextId:t})`。
3. 送出的請求只有 3 個參數：`exploreParams:{action,refId,refIdType}`。

`contextId` 只放在快取的鍵（`queryKey`），不送給服務。

### 3.4 回應的用法

網頁版從 `deeplink.actions` 找 `type` 為 `playback` 的動作，取 `resourceId` 當 `mediaPayload` 的 `playbackId`。這和 omniplay 的 `resource_id` 相同。只有 `refIdType` 要改。

## 4. 修正方式（交 lead 派工）

範圍：`src/disney_play.rs`（含測試）。

1. `/play/<UUID>` 的 `TitleRef` 改成 `kind` 為 `deeplinkId`，`id` 是不加字首的 UUID。
   - 最簡單的改法：刪除 `REF_PLAY`，`parse_url` 的 `/play/` 分支改用 `REF_ENTITY`。
   - `REF_ENTITY` 的值已經是 `deeplinkId`。可以順便改名為 `REF_DEEPLINK`，2 種網址共用。
2. 刪除 `REF_PLAY` 說明中的 `[不確定]`，改寫依據：`/play/` 的 UUID 是 `deeplinkId`（本報告 3.2、3.3）。
3. 不用加 `contextId`。`parse_url` 照舊去掉 query。
4. `id` 照舊轉小寫。網頁版的網址本來就是小寫。

不在本修正內的已知限制：使用者只貼 `/play/` 的 UUID（不是網址）時，`parse_id` 把它當成 `entity-<UUID>`，查詢會失敗。要支援時，另開任務。建議在 `docs/usage.md` 寫明：`/play/` 的 id 要貼完整網址。

## 5. 測試案例

1. `parse_url("https://www.disneyplus.com/zh-hant/play/<UUID>?contextId=x")` 回 `kind` 為 `deeplinkId`、`id` 為 UUID（不加 `entity-`）。
2. 大寫的 UUID 轉成小寫。現有的 `disneyplus.com/play/...AB` 案例改成新的 `kind`。
3. 假 HTTP 回應的流程測試：`/play/` 網址送出的 `getDeeplink` 網址包含 `refId=<UUID>&refIdType=deeplinkId&action=playback`。網址不含 `playbackId` 與 `contextId`。
4. 現有的 `entity-<UUID>` 案例照常通過：`refId=entity-<UUID>&refIdType=deeplinkId`。
5. 原始碼沒有 `"playbackId"` 當 `refIdType` 的值。`mediaPayload` 本文的 `playbackId` 欄位不變。

## 6. 實測

- 修正合併後，由 lead 安排使用者用同一集的網址再試 1 次（Disney+ 租約）。
- 預期：`getDeeplink` 回 200，之後送 `mediaPayload` 與 license 請求。
- `getDeeplink` 仍回錯誤時，只回報操作名稱、HTTP 狀態、錯誤碼。

## 7. 影集詳細頁網址的 getDeeplink 回 500（lead，2026-12-15）

使用者第 2 次試看用詳細頁網址 `/browse/entity-<UUID>`（影集）。結果：`getDeeplink: HTTP 500, error code -`。沒有送 license 請求。

### 7.1 結論

- 網頁版從來不用 `entity-<UUID>` 加 `action=playback` 查 `getDeeplink`。omniplay 這樣查，影集回 500。
- 500 的原因要看服務端，JS 不能證明。可以確定的是：這是網頁版不送的請求。最可能的原因：影集的 entity 沒有對應的播放動作。
- 網頁版的詳細頁先用 `getPage` 取得頁面。播放按鈕來自 `data.page.actions` 中的播放動作。影集的這個動作已經指向某 1 集（繼續觀看或第 1 集），由服務決定。
- 建議 omniplay 照網頁版的順序做：`getPage` → 頁面的播放動作 → 用這個動作的 `deeplinkId` 查 `getDeeplink`（`action=playback`）→ `resourceId`。

### 7.2 證據

來源同第 2 節（`App-ze6aDdlQ.js`、`clientEntry-DqQ-OCm_.js`）。

網頁版呼叫 `getDeeplink`（`action=playback`）只有 3 處，`refIdType` 都是 `deeplinkId`：

| 位置 | `refId` 的來源 |
|---|---|
| `/play/<UUID>` 的路由（`Mp`） | 網址的 UUID |
| 播放器（`uI`） | 播放器狀態的 `deeplinkId`。這個值來自播放動作的 `deeplinkId`（`Bb`、`Nk`） |
| `playbackDeeplink` 動作（`_te`） | 動作的 `refId` |

`/browse/entity-<UUID>` 的路由用 `entity-<UUID>` 查 `getDeeplink` 時，沒有帶 `action`（`go`、`lo`）。回應是瀏覽動作，網頁版取它的 `pageId` 與 `pageStyle`，再查 `getPage`。

詳細頁的按鈕：

1. 頁面元件取目前的頁面（`getPage` 的 `data.page`）。
2. `fie(r)` 從 `r.actions` 產生按鈕清單（`plannedActions`）。
3. `Aie` 依動作的 `type` 產生按鈕。`playback` 是播放按鈕。
4. 按下後（`a2`）：`playbackDeeplink` 先用 `_te` 換成 `playback` 動作。之後用動作的 `deeplinkId` 開 `/play/<deeplinkId>`。
5. 頁面更新時（`wie`），網頁版重新查 `getPage`，取新的 `actions`。所以「繼續觀看」的集數由服務決定。

### 7.3 相關的問題：GUI 的集數 id

`src/disney_catalog.rs` 的 `entity_id`（約第 453 行）對集數這樣產生 id：

- 有 `browse` 動作時，用它的 `pageId`。
- 沒有時，用 `entity-` 加 `playback` 動作的 `deeplinkId`。

集數通常只有 `playback` 動作。產生的 `entity-<deeplinkId>` 交給 `disney_play` 後，會送 `refId=entity-<deeplinkId>&refIdType=deeplinkId&action=playback`。依 7.2，正確的 `refId` 是不加字首的 `deeplinkId`。這個查詢可能也失敗。GUI 播放集數還沒有實測過。

### 7.4 修正方式（交 lead 決定併入 swe-106 或另開任務）

範圍：`src/disney_play.rs`（含測試）。第 3 項另含 `src/disney_catalog.rs`。

1. `PlayEndpoints` 加 `getPage`：`services.explore.client.endpoints.getPage.href`。參數照 `disney_catalog::entity_page`（`pageId`、`disableSmartFocus`、`limit`、`enhancedContainersLimit`）。
2. `TitleRef` 分 2 種：
   - `entity-<UUID>`（詳細頁網址、`entity-` id）：先查 `getPage`。從 `data.page.actions` 取第 1 個 `type` 為 `playback` 的動作，用它的 `deeplinkId`。沒有 `playback`、只有 `playbackDeeplink` 時，用它的 `refId`。都沒有時，回錯誤「這個片名沒有播放動作」，不送 `getDeeplink`。
   - `/play/<UUID>`：直接用 UUID（第 4 節）。
   - 2 種最後都送 `refId=<deeplinkId>&refIdType=deeplinkId&action=playback`，取 `resourceId`。
3. 集數的 id（7.3）：沒有 `browse` 動作時，保留 `playback` 動作的 `deeplinkId`，不加 `entity-`，以 `/play/` 的方式播放。這會改 `Episode.id` 的格式，要確認 GUI 與 `play` 指令的用法。
4. 電影的 `entity-<UUID>` 也走第 2 項。網頁版的電影詳細頁一樣用頁面的播放動作。

### 7.5 測試案例

1. 假的 `getPage` 回應有 `playback` 動作（`deeplinkId` 為 `d1`）：送出的請求依序是 `getPage`（`pageId=entity-<UUID>`），然後 `getDeeplink`（`refId=d1&refIdType=deeplinkId&action=playback`）。網址不含 `refId=entity-`。
2. 只有 `playbackDeeplink` 動作（`refId` 為 `r1`）：`getDeeplink` 的 `refId=r1`。
3. 沒有播放動作：回錯誤，沒有送 `getDeeplink` 與 `mediaPayload`。
4. `/play/<UUID>`：不查 `getPage`，直接查 `getDeeplink`（第 5 節的案例照舊）。
5. 第 3 項如果實作：集數項目只有 `playback` 動作時，`Episode.id` 是不加字首的 `deeplinkId`，播放時送 `refId=<deeplinkId>`。

### 7.6 實測

- 合併後，由 lead 安排使用者用同一部影集的詳細頁網址再試 1 次。
- 預期：`getPage` 與 `getDeeplink` 都回 200，之後送 `mediaPayload`。
- 只回報操作名稱、HTTP 狀態、錯誤碼。
