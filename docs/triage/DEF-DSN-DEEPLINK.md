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
