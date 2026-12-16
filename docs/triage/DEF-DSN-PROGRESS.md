# DEF-DSN-PROGRESS：Disney+ 進度回報回 HTTP 400

lead 交接單 `wt/lead-build/triage-dsn-progress.md`。triage，2026-12-16。

## 1. 結論

確定：

- 每次進度回報都失敗，不是間歇。2 份 log 中有 12 次回報，12 次都是 HTTP 400。成功的回報會印 `[disney] progress <事件> sent`，2 份 log 都沒有這一行。
- 網址錯誤：SDK 設定的 `httpEnvelope.send` 網址是 `https://disney.api.edge.bamgrid.com/envelope/v2?tokenState={condition}`，`templated: true`。omniplay 不替換 `{condition}`，送出的網址含字面的 `{condition}`。網頁用戶端把它換成 `fresh`（目前的 token）或 `stale`。
- 本文格式錯誤：網頁用戶端送 1 批信封（`{"events":[信封…],"client":{…}}`）。每個信封有 `type`（例如 `urn:dss:event:client:playback:heartbeat:v1`）、`data`、`id`、`time`、`source`、`schemaurl`、`subject`。omniplay 送的是自己猜的格式（`eventType: "playbackStarted"`），`src/disney_play.rs` 632 行已經標了 `[不確定]`。
- 錯誤訊息不符：進度回報的錯誤共用播放請求的錯誤函式 `answer_error`（`src/disney_play.rs` 177 行），所以文字是「無法開始播放……已停止播放」。這個訊息只寫到 stderr，不顯示在畫面上，播放也沒有停。

[不確定]：

- 400 由網址還是本文造成。2 個都錯，要一起修。
- 格式修正後，服務是否儲存觀看進度。SG 的註解寫：缺少一組欄位時，服務回應成功但不儲存（`dsn/progress.py:56-60`）。網頁用戶端實際送的欄位要用帳號觀察（第 7 節）。

## 2. 調查範圍

- 沒有送 Disney+ 請求，沒有讀 `~/.config/omniplay/`，沒有動使用者的程序（PID 30612）。
- log：lead 的 `pbd-r.txt`（541 行）、coordinator 的 `pBD.txt`（79 行）。用 `rg -v 'eyJ|Bearer|hmac=|psid=|aid=|did='` 過濾後讀取。
- 程式：main b329317 的 `src/disney_play.rs`、`src/bin/omniplay/commands/disney_open.rs`。
- 公開資料：
  - SDK 設定檔（DEF-DSN-MEDIA 第 2 節取得，不需登入）：`services.httpEnvelope`。
  - 網頁的 `js-client-sdk-WPf8JOpi.js`（build `ac4ae4da_bap`）。只有 1 行，位置寫位元組位移。
  - `playback-session.js`（DEF-DSN-MULTIMAP 第 2 節）。
  - SG：`slyguy.disney.plus` 0.20.34（research.md 第 0 節的來源），`resources/lib/progress.py` 與 `api.py`。

## 3. 證據

### 3.1 log 的統計

| 事件 | 次數 | 成功 | 失敗（HTTP 400） |
|---|---|---|---|
| `playbackStarted` | 1 | 0 | 1 |
| `playbackHeartbeat` | 7 | 0 | 7 |
| `playbackPaused` | 2 | 0 | 2 |
| `playbackResumed` | 2 | 0 | 2 |

- 來源：`pbd-r.txt` 第 345 到 529 行。`pBD.txt` 的 79 行是同一段播放的後半，事件相同，不重複計算。
- 第 1 個事件在畫面出現後約 0.5 秒送出。之後依 30 秒心跳、暫停、繼續送出。失敗和事件種類、間隔、順序都沒有關係。
- 回應沒有錯誤碼（`error code -`）。
- license 成功（674 bytes），影片分段持續下載，播放沒有停。

### 3.2 網址

SDK 設定 `services.httpEnvelope.client.endpoints.send`：

```
"href": "https://disney.api.edge.bamgrid.com/envelope/v2?tokenState={condition}",
"method": "POST",
"templated": true
```

網頁 SDK（`js-client-sdk-WPf8JOpi.js` 位移 274836）：

```
send(u){const{envelopeBatch:c,isFresh:h}=u,m=h?n.x1.fresh:n.x1.stale, ...
  requestOptions:{requestTokenReplacements:{condition:m},body:R} ...
```

`n.x1` 的值是 `fresh` 與 `stale`（位移 251273）。omniplay 的 `send_event`（`src/disney_play.rs` 611、612 行）送 `ep.href.clone()`，沒有替換。

SG 換成 `valid`（`api.py` 的 `update_resume`）。網頁用戶端用 `fresh`，修正照網頁用戶端。

### 3.3 本文

網頁 SDK 組成 1 批信封（位移 253138）：

```
{events: s.map(g => g.envelope), accessToken: (stale 時才有), client: u}
```

- `client` 是 SDK 的 `fedContext`。內容是 SDK、應用程式、裝置的描述。網頁的值要觀察（第 7 節）。
- 信封（`SDK.EventEdge.MessageEnvelope`，位移 277898）是 CloudEvents 的格式：`id`、`time`、`type`、`source`、`data`、`schemaurl`、`subject`、`datacontenttype`。
- 播放事件的 `type`（網頁 SDK 與 `playback-session.js` 都有）：
  - `urn:dss:event:client:playback:startup:v1`
  - `urn:dss:event:client:playback:event:v1`
  - `urn:dss:event:client:playback:heartbeat:v1`

SG 的格式和上面一致（`progress.py`）：

- 第 1 次回報：9 個 `startup`（`startupActivity` 從 `requested` 到 `ready`），1 個 `event`（`playbackActivity: started`），1 個 `heartbeat`。
- 之後每 30 秒：1 個 `heartbeat`（`playheadPosition` 毫秒、`playbackState`、`playbackDuration`）。
- `data` 有 `playbackSessionId`（和 `mediaPayload` 的相同）、`mediaTitle`、`contentDurationMs`、`subscriptionType`，以及約 35 個固定的 QoE 欄位。
- `subject` 是 `sessionId=<服務的 session id>,profileId=<設定檔 id>`。
- SG 的 `client` 與部分欄位描述 Android TV 裝置。決定 56 不允許用這些值。

omniplay 送的本文（`event_body`，`src/disney_play.rs` 634 行）：

```
{"events":[{"eventType":"playbackStarted","playbackSessionId":…,"contentId":…,"playheadPositionMs":…,"timestamp":…}]}
```

沒有 `type`、`data`、`client`。事件名稱不是 URN。

### 3.4 其他檢查項目

| 項目 | 結果 |
|---|---|
| `playbackSessionId` 和 `mediaPayload` 一致 | 一致。`open_with` 產生 1 個 `session_id`，同時用在 `playback_url` 與 `Progress::new`（`src/disney_play.rs` 844、862 行） |
| token 更新後用了舊的 token | 沒有。`call` 每次都經 `access()` 取 token，快過期時更新（`src/disney_play.rs` 457、466 行） |
| 端點的 headers | `call` 用 `request_headers` 加上設定檔的 headers，和其他請求相同 |
| 時間戳 | omniplay 用 UNIX 毫秒數字。網頁的信封 `time` 是 ISO 8601 字串 |

## 4. 錯誤訊息（問題 2）

- 來源：`answer_error`（`src/disney_play.rs` 170 到 179 行）。不在錯誤對照表中的狀態，一律用「無法開始播放（<請求>：HTTP <狀態>），已停止播放。請稍後再重新播放。」這句是給播放請求用的。
- 進度回報的錯誤由 `disney-progress` 執行緒處理（681 行）：只寫 stderr，不回傳給播放器。所以畫面不顯示，播放不停。
- 401 與 5xx 也有同樣的問題：`classify` 回 `PlayError::Auth` 或 `Unavailable`，文字也寫「已停止播放」。

建議：

1. 進度回報失敗只寫 log，不停止播放，不顯示在畫面上。進度回報不是播放的必要條件（research 6.3）。
2. log 照實際行為寫，例如：`[disney] progress heartbeat not sent (HTTP 400); playback continues`。
3. `send_event` 不經 `answer_error` 的使用者訊息。做法：`call` 分出 1 個回傳狀態碼的內部函式，`send_event` 自己產生錯誤文字。`[disney] progress: HTTP 400, error code -` 這行保留。
4. 連續失敗時不刷 log：同一個錯誤第 3 次之後，每 10 次印 1 行（swe 決定數值）。

## 5. 影響

- 確定：服務沒有收到任何進度。網頁版的「繼續觀看」與觀看進度不會更新。
- license 的釋放：Disney+ 沒有釋放請求（research 4.3）。engine 結束時銷毀 CDM。這和進度回報無關。
- 同時播放數：[不確定]。服務可能用進度事件或 EventEdge 的連線判斷播放中的裝置。要觀察（第 7 節第 4 項）。
- 播放本身：沒有影響。

## 6. 修正方式（交 lead 派工）

範圍：`src/disney_play.rs`（含測試）。

分 2 步。第 1 步不需要帳號觀察，可以先做。

### 6.1 第 1 步：網址與錯誤處理

1. `send_event` 把網址中的 `{condition}` 換成 `fresh`。設定檔沒有 `{condition}` 時，網址照舊。
2. 錯誤處理照第 4 節的建議。
3. 本文暫時不改。第 1 步合併後，400 可能仍然出現（本文錯誤），但 log 會寫實際行為。

### 6.2 第 2 步：本文格式（要先觀察，第 7 節）

1. `event_body` 改成信封批次：`{"events":[…],"client":{…}}`。
2. 事件依網頁用戶端：
   - 開始：`startup` 事件與 `event`（`playbackActivity: started`）。
   - 暫停、繼續、結束：`event`，`playbackActivity` 用觀察到的值。
   - 每 30 秒：`heartbeat`。
3. `data` 的欄位只用觀察到的網頁用戶端欄位。裝置、SDK、播放器的值用網頁用戶端（Chrome on Linux）的值，和 `disney_auth` 的 User-Agent 與 `X-BAMSDK-*` 一致。不用 SG 的 Android TV 值（決定 56）。
4. `subject` 要服務的 session id 與設定檔 id。取得方式照觀察結果。
5. `EV_*` 常數改成 URN 與 `playbackActivity` 的值。

硬界線：只改請求格式與錯誤處理。不改串流，不宣稱其他裝置。

## 7. 要用帳號觀察的項目（交 lead 安排）

用 Chrome 的網頁版播 1 部片約 2 分鐘，中間暫停 1 次、繼續 1 次。在「Network」分頁記錄。不貼 token、cookie、email。

1. 播放時有沒有 POST `envelope/v2`。有的話，記下 `tokenState` 的值。沒有時，記下 WebSocket（`socket` 服務）的網址主機。網頁用戶端可能優先用 WebSocket，HTTP 只是備用。
2. 1 個 `heartbeat` 信封的 `data` 欄位名稱清單，與每個欄位的型別。值只記非帳號的值（例如 `playbackState`、`videoPlayerName`）。
3. `client` 區塊的欄位與值（SDK 版本、平台、裝置）。
4. 暫停、繼續時送的 `event` 信封的 `playbackActivity` 值。
5. `subject` 的格式（只記欄位名稱，不記 id）。
6. 5 分鐘後，網頁版的「繼續觀看」有沒有這部片，位置是否正確（research T10）。

如果第 1 項的結果是只用 WebSocket：第 2 步要改成 EventEdge 的 WebSocket，範圍變大。請 lead 再交 triage 評估。

## 8. 測試案例

第 1 步：

1. 設定檔的 `send` 網址含 `{condition}`：送出的網址是 `…/envelope/v2?tokenState=fresh`，不含 `{`。
2. 網址沒有 `{condition}`：網址不變。
3. 進度回報回 400：log 有 `progress <事件> not sent (HTTP 400); playback continues`。log 沒有「已停止播放」。播放器沒有收到錯誤。
4. 進度回報回 401 與 503：同第 3 項。
5. 連續 20 次失敗：「not sent」的行數符合第 4 節第 4 項的規則。
6. 現有的測試 `progress_start_pause_heartbeat_end_same_id` 照常通過（只改網址）。

第 2 步：

7. 第 1 次回報的批次包含 `startup` 與 `event`（`started`）。之後只有 `heartbeat`。
8. 每個信封都有 `id`、`time`（ISO 8601）、`type`、`source`、`data`、`schemaurl`。
9. 所有信封的 `data.playbackSessionId` 和 `mediaPayload` 的 `tracking.playbackSessionId` 相同。
10. 本文不含 `android`、`SHIELD`、`NVIDIA`。`client` 的平台值和 `X-BAMSDK-Platform` 相同。
11. 本文與 log 都不含 token（`assert_no_token`）。

## 9. 實測

- 第 1 步合併後：qa 或使用者播 1 次。預期 log 寫實際行為。HTTP 狀態可能仍是 400。
- 第 2 步合併後：播到 10:00 停止，5 分鐘後看網頁版的繼續觀看（research T10）。
