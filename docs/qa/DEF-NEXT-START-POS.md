# qa 觀察：DEF-NEXT-START-POS 第 5 節

- **計畫：** `docs/triage/DEF-NEXT-START-POS.md` 第 5 節。併在 G6-SEEK-NFLOW 的 Netflix 租約中做（lead 核准，`wt/lead-build/qa-nflow-plan.md` B 段，回覆 `qa-nflow-reply.md`）。
- **日期：** 2026-12-17 06:02:02～06:07:42。G6-SEEK-NFLOW 的 A 段在 05:56:53 結束（`license released`），間隔 309 秒。
- **租約：** Netflix 主租約 `G6-SEEK-NFLOW`，06:07:57 歸還。
- **瀏覽器：** 9336（無頭，設定檔 #2）。輸入只用 `Page.navigate`。`Runtime.evaluate` 只讀，只把 `<video>.muted` 設為 `true`。
- **記錄：** 回應只在記憶體解析，只寫欄位名稱、數值與片子 id。寫檔前的自我掃描 0 個命中。
- **帳號的觀看紀錄：** 這次播放會留下第 5 集最後約 5 分鐘、第 6 集開頭約 5 分鐘的觀看紀錄（lead 同意）。

## 片子

- 影集 81697769（第 1 季 81697770，12 集）。
- 第 N 集：第 5 集 81697779，`runtime 3931s`。
- 第 N+1 集：第 6 集 81697780，`runtime 3980s`。
- 第 1～4 集已有 bookmark，第 5 集以後沒有。

## 觀察前（omniplay，不播放）

- `omniplay catalog episodes 81697770`（05:58）：第 6 集 `bookmark -`（沒有觀看進度）。第 5 集也是 `bookmark -`。

## 網頁版

- 開 `/watch/81697779?t=3631`。第 1 次讀到 `currentTime` 3632.528，`duration` 3932。
- 每 0.5 秒讀 1 次 `currentTime` 與畫面上的按鈕（`data-uia`）。

### 1. 第 N 集的 `PlayerMetadataData`

來源是 `/graphql` 回應的 `data.entities[0]`（`videoId` 81697779）。

| 欄位 | 值 |
|---|---|
| `startRecapOffsetMs` | 0 |
| `endRecapOffsetMs` | 0 |
| `startCreditOffsetMs` | 0 |
| `endCreditOffsetMs` | 0 |
| `logicalEndOffsetSec` | 3653 |

### 2. 第 N 集的 Falcor `postplay`

來源是 `pathEvaluator` 回應的 `videos.<id>.postplay.value[0]`。

| 欄位 | `currentEpisodeSeamlessData`（第 5 集） | `items[0].actions[0]`（第 6 集 81697780） |
|---|---|---|
| `seamlessStart` | 10 | 5 |
| `seamlessStartMillis` | 10010 | 5922 |
| `seamlessEnd` | 3653 | 3698 |
| `seamlessEndMillis` | 3653900 | 3698778 |
| `seamlessCountdownSeconds` | 5 | 沒有 |

- `postplay` 中名稱含 `seamless` 或 `start` 的欄位：`currentEpisodeSeamlessData`、`seamlessCountdownSeconds`、`seamlessEnd`、`seamlessEndMillis`、`seamlessStart`、`seamlessStartMillis`。沒有其他欄位。

### 3. 倒數按鈕

| `currentTime` | 按鈕 |
|---|---|
| 3655.209 | `watch-credits-seamless-button` 與 `next-episode-seamless-button-draining` 出現 |
| 3660.251 | `next-episode-seamless-button-draining` 消失，`next-episode-seamless-button` 出現 |
| 下 1 次讀取 | 已經換到第 6 集 |

- 每 0.5 秒讀 1 次，所以出現時間的誤差最多 0.5 秒。
- 倒數出現的位置 3655.209 秒。和 `logicalEndOffsetSec`（3653）差 2.2 秒，和 `seamlessEndMillis`（3653.900 秒）差 1.3 秒。`creditsOffset` 這次沒有讀到。
- 倒數約 5 秒（3655.2 到 3660.3），和 `seamlessCountdownSeconds` 5 相同。

### 4. 換到第 N+1 集

- 自動換集。第 1 次讀到的 `currentTime` 是 **6.246**（`videoId` 81697780）。
- 第 6 集的 `PlayerMetadataData`：4 個 `*OffsetMs` 都是 0，`logicalEndOffsetSec` 3698。
- 第 6 集的 `postplay.currentEpisodeSeamlessData`：`seamlessStartMillis` 5922，`seamlessEndMillis` 3698778，`seamlessCountdownSeconds` 5。

### 5. 第 N+1 集的略過按鈕

- 第 6 集從 6.246 秒播到 306.424 秒，「略過介紹」與「略過前情提要」都沒有出現。這段時間的按鈕只有開頭消失的 2 個倒數按鈕。
- 4 個 `*OffsetMs` 都是 0，和沒有出現按鈕一致。

## 判讀表的對照（triage 判讀用）

| 第 N+1 集的開始位置 | 比較的值 | 是否相等 |
|---|---|---|
| 6.246 秒 | 觀察前的 bookmark：沒有 | 不相等 |
| 6.246 秒 | `endRecapOffsetMs`：0 | 不相等 |
| 6.246 秒 | `endCreditOffsetMs`：0 | 不相等 |
| 6.246 秒 | 第 6 集的 `seamlessStartMillis`：5922（5.922 秒） | 相等（差 0.324 秒，讀取間隔 0.5 秒以內） |

- 第 N+1 集從 `seamlessStart` 開始播放（銜接位置）。

## 其他

- 網頁版的 license 請求 2 次，release 請求 5 次（路徑名稱的計數）。結束時開 `about:blank`。
- 這部影集沒有前情提要與片頭的標記。要觀察「略過」按鈕，要用別的影集 **[不確定]**。

## 原始資料

- qa scratchpad 的 `nflow/nextpos.mjs`、`nflow/b.json`、`nflow/b.out`（本機，沒有 commit）。

## 6. DEF-NEXT-COUNTDOWN-POS 前提 2：`creditsOffset` 與 `seamlessEnd`

- **交接單：** lead `wt/lead-build/qa-countdown-pos.md`。
- **日期：** 2026-12-17 07:24:56～07:25:03。Netflix 主租約 `DEF-NEXT-START-POS`（07:24:44～07:54），和第 7 節同一個租約。
- **執行檔：** `bc1b69c` 的 release 執行檔（30852976 bytes）。main HEAD `3c8465e` 的 `src`、`Cargo.*` 和它相同。
- **指令：** `omniplay catalog details <集的 id>`，每集 1 次。只記 `credits` 與 `runtime` 的秒數。沒有播放，沒有開網頁版。

| 集 | id | `runtime` | `creditsOffset` | `seamlessEnd`（本文件第 2、4 節） | 差（`creditsOffset` − `seamlessEnd`） |
|---|---|---|---|---|---|
| 第 5 集 | 81697779 | 3931 s | 3653 s | 3653.900 s（`logicalEndOffsetSec` 3653） | −0.900 s |
| 第 6 集 | 81697780 | 3980 s | 3698 s | 3698.778 s（`logicalEndOffsetSec` 3698） | −0.778 s |
| 第 7 集 | 81697781 | 4157 s | 3875 s | 沒有觀察 | 沒有 |

- 第 5、6 集的 `creditsOffset` 等於 `logicalEndOffsetSec`，比 `seamlessEnd` 早不到 1 秒。
- 第 4 節的「`creditsOffset` 這次沒有讀到」是指網頁版的回應。`catalog details` 讀得到。
- 第 7 節的實測：omniplay 的倒數從 3698.028 秒開始（`countdown start pos=3698.028 credits=3698`）。網頁版第 5 集的倒數在 3655.209 秒出現，比 `creditsOffset` 晚 2.2 秒。

## 7. issue #291 驗收 5：換集的開始位置（`bc1b69c`）

- **日期：** 2026-12-17 07:30:49～07:39:48。租約同第 6 節，07:40 歸還。
- **方式：** 主 tree 的 `tools/nflease.py run --` 加 `tools/headless.sh`，`OMNIPLAY_NO_AUDIO=1`。`browse` 搜尋片名，開詳細頁，按 `Enter` 播放。詳細頁開啟時已選好第 6 集（`play pick season=1 episode=6 id=81697780 resume=true`），不用選集。視窗模式。
- **播放前：** `catalog episodes 81697770`（07:24:48）：第 6 集 `bookmark 305s`（網頁版第 5 節留下），第 7 集 `bookmark -`。符合「第 7 集沒有 bookmark」的條件。
- **空跑（07:25，0 個 license）：** 搜尋第 1 筆開的是 `page=details open id=81697769`。

### 7.1 第 1 次播放（07:30:49～07:32:48）：沒有換集，不算數

- 腳本的 `40:seek=3668` 沒有執行：`script: unknown action seek=3668`。`browse` 的腳本沒有 `seek=`，只有 `play` 的腳本有。
- 第 6 集從 bookmark 305 秒播到 393 秒，按 `Q` 結束。`play end id=81697780 via=Q license released`。
- 這次也有 `[catalog] postplay: none (no postplay)`。

### 7.2 第 2 次播放（07:37:49～07:39:48）

改用 `tap=1170,666` 點進度列。

| 時間 | log |
|---|---|
| t=21.666 | `play start position id=81697780 start_s=393 (bookmark)`（第 1 次留下的 bookmark） |
| 第 6 集開始後 | `[catalog] postplay: none (no postplay)` |
| 第 6 集 t=18.375 | `seek via=click target=3670.129 from=410.232` |
| 第 6 集 t=46.483 | `next: countdown start pos=3698.028 credits=3698 secs=5` |
| 第 6 集 t=51.484 | `next: play episode=7 via=countdown unattended=0` |
| t=73.759 | `play end id=81697780 via=next license released` |
| t=73.759 | **`play next start=0 source=zero seamless_ms=-`** |
| t=74.900 | `license request id=81697781`，`next transition end id=81697781 ms=1141 frames=5 details_draws=0 list_draws=0` |
| 第 7 集開始後 | `[catalog] postplay: none (no postplay)`，`[events] start position=0 ok` |
| t=112.425 | `play end id=81697781 via=Q license released` |

| 驗收 5 的項目 | 判定 | 證據 |
|---|---|---|
| log 有 `play next start=<秒> source=seamless` | **FAIL** | `source=zero seamless_ms=-` |
| `start` 等於 `seamless_ms` 進位，而且大於 0 | **FAIL** | `start=0`，沒有 `seamless_ms` |
| 第 7 集第 1 個畫面和 `start` 差 1 秒以內 | 不適用 | `start=0`，`start position=0 ok` |
| 倒數結束自動換集（前提） | PASS | `via=countdown`，換到 81697781 |
| license | PASS | `license ok` 2 次，2 次都有 `license released`。先釋放第 6 集，再請求第 7 集 |
| 轉場 | PASS | 5 格都是 `details_draws=0 list_draws=0` |

- **原因（log 能看到的部分）：** 2 集開始播放後都有 `postplay: none (no postplay)`。依 `src/catalog.rs:982` 與它的測試，這表示 Falcor 回應中 `videos.<id>.postplay` 不存在，或是空的 sentinel。請求本身沒有失敗。所以換集時照規則 (3) 從 0 秒開始。
- 網頁版在第 5 集播到片尾前約 5 分鐘時讀得到 `postplay`（第 2 節）。omniplay 在開始播放時讀。差在請求的時間、路徑或參數，還是帳號狀態，**[不確定]**，交 triage。
- **判定：驗收 5 FAIL。** 換集本身正常，開始位置沒有用銜接位置。

### 7.3 紀錄與帳號

- log 寫檔前遮掉網址。掃描結果：cookie、token、MSL 字串 0 筆，帶參數的網址 0 筆，32 字元十六進位 0 筆。沒有截圖。
- 沒有 E123、Quota、LEASE WARN。
- 帳號的觀看紀錄：第 6 集 305～393 秒、3670～3702 秒，第 7 集 0～35 秒。第 7 集現在有 bookmark，下次重測要用別的集，或先確認 bookmark。
- 原始資料：qa scratchpad 的 `nsp/`（`nsp.sh`、`dry.log`、`play1.log`、`play.log`、`cat.txt`）。本機，沒有 commit。

## 8. 觀察 O-PP：網頁版的 `postplay` 請求（triage 7.4 節）

- **交接單：** lead `wt/lead-build/qa-opp.md`。計畫 `wt/lead-build/qa-opp-plan.md`。
- **日期：** 2026-12-17 07:58:19～07:59:09。Netflix 主租約 `DEF-NEXT-START-POS`（07:58:09～08:13），07:59 歸還。
- **瀏覽器：** 9336（無頭，`--mute-audio`）。設定檔畫面出現 1 次，選 #2。輸入只用 `Page.navigate`。`Runtime.evaluate` 只讀，只把 `<video>.muted` 設為 `true`。例外是第 5 項的 1 次 `fetch`。
- **片子：** 影集 81697769 第 1 季第 8 集 81697782。開播後 3.4 秒、`currentTime` 1.1 秒時開 `about:blank`。license 請求 1 次，release 請求 3 次（路徑名稱的計數）。
- **紀錄：** 回應只在記憶體解析。不截圖。不記 cookie、`authURL` 的值、設定檔 id、片名。

### 8.1 第 1、2 項：請求

| 項目 | 網頁版 | omniplay（`docs/catalog/api.md` 1.4 節） |
|---|---|---|
| 方法 | `POST` | `POST` |
| 網址路徑 | `/nq/website/memberapi/release/pathEvaluator` | 相同 |
| 本文格式 | `application/x-www-form-urlencoded` | 相同 |
| **本文參數** | **`callPath`、`param` 3 個、`authURL`** | `path`、`authURL` |
| **path 的值** | **`callPath=["videos",<id>,"postplay"]`** | `path=["videos",<id>,"postplay"]` |
| **查詢參數 `method`** | **`call`** | 沒有 |
| 查詢參數（其他） | `webp=true`、`drmSystem=widevine`、`isVolatileBillboardsEnabled=true`、`isTop10Supported=true`、`hasVideoMerchInBob=true`、`hasVideoMerchInJaw=true`、`falcor_server=0.1.0`、`withSize=true`、`materialize=true`、`original_path=/shakti/mre/pathEvaluator` | 1.4 節的 8 個 |
| 開始請求的時間 | 開 `/watch/` 後約 3 秒（`currentTime` 1.1 秒） | 播放器開啟後 |

- 網頁版用 Falcor 的 **call**（`method=call` 加 `callPath`），不是 get（`path`）。這是 omniplay 與網頁版最大的差異。
- 3 個 `param` 的值這次沒有記錄。**[不確定]** 內容要另外觀察。
- `requestWillBeSent` 的 header（23 個）：`content-type`、`referer`、`sec-ch-ua`、`sec-ch-ua-mobile`、`sec-ch-ua-model`、`sec-ch-ua-platform`、`sec-ch-ua-platform-version`、`user-agent`、`x-netflix.browsername`、`x-netflix.browserversion`、`x-netflix.client.request.name`、`x-netflix.clienttype`、`x-netflix.esn`、`x-netflix.esnprefix`、`x-netflix.nq.stack`、`x-netflix.osfullname`、`x-netflix.osname`、`x-netflix.osversion`、`x-netflix.request.attempt`、`x-netflix.request.client.context`、`x-netflix.request.client.user.guid`、`x-netflix.request.id`、`x-netflix.uiversion`。
- `requestWillBeSentExtraInfo` 另外有：`:authority`、`:method`、`:path`、`:scheme`、`accept`、`accept-encoding`、`accept-language`、`content-length`、`cookie`（不記值）、`origin`、`priority`、`sec-fetch-dest`、`sec-fetch-mode`、`sec-fetch-site`。

`x-netflix.*` 的值：

| header | 值 |
|---|---|
| `x-netflix.browsername` | `Chrome` |
| `x-netflix.browserversion` | `156` |
| `x-netflix.osname` | `Linux` |
| `x-netflix.osfullname` | `Linux` |
| `x-netflix.osversion` | `0.0.0` |
| `x-netflix.clienttype` | `akira` |
| `x-netflix.uiversion` | `v9073379c` |
| `x-netflix.nq.stack` | `prod` |
| `x-netflix.client.request.name` | `ui/falcorUnclassified` |
| `x-netflix.esnprefix` | `NFCDCH-LX-` |
| `x-netflix.esn` | 裝置識別，不記值。格式：`NFCDCH-LX-` 字首，共 40 字元 |
| `x-netflix.request.client.user.guid` | 帳號識別，不記值。格式：26 字元，大寫英數 |
| `x-netflix.request.client.context` | JSON，key 只有 `appstate`，值 `foreground` |
| `x-netflix.request.id` | 每次不同。32 字元小寫十六進位 |
| `x-netflix.request.attempt` | 1 字元 |

### 8.2 第 3 項：回應

- HTTP 200，2473 bytes。頂層 `paths`、`jsonGraph`。`jsonGraph` 只有 `videos`。
- `videos.<第 8 集 id>` 只有 `postplay`，`$type` 是 `atom`，有 `value`。
- `value[0]` 的 key：`UUID`、`type`、`autoplay`、`autoplaySeconds`、`actions`、`actionsInitialIndex`、`itemsInitialIndex`、`seasonRenewal`、`endingEmotionalTagOrdinal`、`currentEpisodeSeamlessData`、`requestId`、`items`、`itemCount`、`assets`、`audioAssets`。
- `items[0].actions[0].seamlessStartMillis` 5922（第 9 集），下一集 id 是數字。`currentEpisodeSeamlessData.seamlessEndMillis` 3608646（第 8 集）。

### 8.3 第 4 項：詳細頁（不播放）

- 開 `/title/<id>` 停 12 秒：`pathEvaluator` 請求 0 個，`postplay` 請求 0 個。
- 網頁版在詳細頁不讀 `postplay`。詳細頁有預告影片在播（`<video>` 沒有暫停，已靜音）。這不是單集的播放。

### 8.4 第 5 項：在沒有播放的頁面重送

- 開 `/browse`（不是 `/watch/`），用 `fetch` 重送 8.1 節的同一個請求 1 次。網址、方法、本文不改。header 送 `requestWillBeSent` 中可以由程式設定的 16 個（`content-type` 與 `x-netflix.*`），`cookie` 由瀏覽器附上。
- 結果：HTTP 200，2473 bytes，**有 `postplay`**，內容的 key 與數值和 8.2 節相同。
- **判讀：** 服務在沒有播放時也回 `postplay`。所以 omniplay 沒有拿到 `postplay` 的原因是請求的差異，不是播放狀態。8.1 節中最大的差異是 Falcor call 與 get 的不同。header 的影響這次沒有分開測 **[不確定]**。

### 8.5 執行中的問題（已通知 lead）

- **租約的間隔：** `nflease.py status` 顯示「next license allowed in 125 s」，qa 沒有等就開播。license 請求比 300 秒的間隔早約 2 分鐘。沒有 E123。
- **自我掃描的遺漏：** 腳本把 `x-netflix.esn` 與 `x-netflix.request.client.user.guid` 的值寫進 scratchpad 的 `opp.json`。自我掃描沒有涵蓋這 2 種格式。repo 與 issue 沒有寫入。
- **lead 的處理（`wt/lead-build/qa-opp-reply.md`）：**
  - 間隔：沒有 E123，不另外處理。`opp.mjs` 開頭已加 `nflease.py status` 的檢查，`next license allowed in` 不是 0 時停止，不播放。
  - 識別碼：刪除 `opp/opp.json`。`opp.mjs` 改成 `x-netflix.*` 一律只記格式，只有 8.1 節表中的 App 常數記值。自我掃描另加 ESN 與帳號識別碼的格式。
  - 檢查：用 `rg -l -uu` 加 2 個值的片段，只數檔案數，不輸出值。qa scratchpad 與背景工作的輸出 0 個，`docs/qa/` 0 個，repo 工作目錄 0 個，`wt/lead-build/` 0 個。`git log --all -p -G` 0 個 commit。
  - scratchpad 已清除，檢查 0 筆。
- **帳號的觀看紀錄：** 第 8 集 0～約 2 秒。lead 指示之後的 Redo 驗收改用第 8 集換到第 9 集。

### 8.6 原始資料

- qa scratchpad 的 `opp/opp.mjs`（本機，沒有 commit）。`opp.json` 已刪除，本節的數值從它抄錄，識別碼已改成格式。

## 9. 觀察 O-PP2：call 請求的 3 個 `param`（triage 8.3 節）

- **計畫：** `wt/lead-build/qa-opp2-plan.md`。
- **日期：** 2026-12-17 08:02:41～08:02:49。Netflix 主租約 `DEF-NEXT-START-POS`（08:02:37～08:12），08:03 歸還。
- **間隔：** 開播前 `nflease.py status` 沒有 `next license allowed in`（前次播放 07:55:24 結束）。腳本開頭的檢查通過。
- **瀏覽器：** 9336。開 `/watch/81697782`（第 8 集），3.7 秒後 call 請求送出，`currentTime` 0.7 秒時開 `about:blank`。license 請求 1 次，release 請求 3 次（路徑名稱的計數）。沒有重送請求。
- **記錄：** 只在記憶體解析。寫檔前掃描 `eyJ`、`Bearer`、`@`、`http`、UUID、ESN 與帳號識別碼的格式、`authURL` 的值：0 個命中。

本文參數依序是 `callPath`、`param`、`param`、`param`、`authURL`。`callPath` 是 `["videos",<片子 id>,"postplay"]`。

| 順序 | 原始字串長度 | JSON 型別 | 值 |
|---|---|---|---|
| 1 | 6 | string | `"webp"` |
| 2 | 5 | boolean | `false` |
| 3 | 5 | boolean | `false` |

- 3 個都是 JSON 編碼的常數。沒有片子 id、帳號、設定檔或裝置的識別碼。
- 本文中的形式是 `param="webp"`、`param=false`、`param=false`（URL 編碼前）。
- 原始資料：qa scratchpad 的 `opp/opp2.mjs`、`opp/opp2.json`（本機，沒有 commit）。

## v0.5.0-rc.1 重測

- **版本：** v0.5.0-rc.1（`0121c5a4`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `af6eb69ae0a11b30`）
- **判定：** PASS（不用帳號的範圍，帳號實測另記）
- **日期：** 2026-12-17 23:53
- **執行環境：** 暫時的 `HOME` 與 3 個 XDG 變數。主 tree 的 `tools/headless.sh`，`OMNIPLAY_NO_AUDIO=1`。`browse --fake tests/fixtures/browse`（取自 `0121c5a4`），「接力測試影集」（Sintel）。腳本和合併時相同：`2:key=enter;4:key=slash;5:text=接力測試;8:key=down;9:key=enter;12:key=enter;55:key=escape;57:key=q`。負載 load average 12～47（16 核）。
- **帳號實測，qa 另做：** Redo 驗收 3（Netflix 的 `postplay` call 請求與 `source=seamless` 的換集）。

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| 驗收 1：單元測試 | PASS | 引用 rc 的 `cargo test`（`docs/releases/v0.5.0-rc.1.log`）：`catalog::tests::postplay_call_request`、`postplay_call_refresh_and_retry`、`postplay_parse`、`postplay_shapes`、`postplay_missing_fields`、`playreport::tests::next_start_rule`、`netdelay::tests::postplay_passes_through`、`browse::tests::next_start_in_the_transition`，8 個都是 ok |
| 驗收 2：fake 倒數結束換集 | PASS | `play pick season=1 episode=1 id=89000101`。`next: countdown start pos=20.000 credits=20 secs=5`，`next: play episode=2 via=countdown`。`t=39.046 play end id=89000101 via=next license released`，同一個時間 `play next start=0 source=zero seamless_ms=-`。`t=39.656 license request id=89000102`（先釋放再請求）。轉場 5 格都是 `details_draws=0 list_draws=0`。第 2 集 `start position=0 ok` |
| log | PASS | 1 次執行，結束碼 0。`panic` 0 行。第 2 集 `play end ... via=Esc license released` |

- 假資料沒有 `postplay`，所以 fake 的換集一定是 `source=zero`，和合併時相同。

## v0.5.0-rc.2

- **版本：** v0.5.0-rc.2（`a5726faa`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `06c2093d36dfa860`）
- **判定：** 引用 v0.5.0-rc.1 的結果（上一節）。
- **日期：** 2026-12-18
- **理由：** rc.1 到 rc.2 只多 1 個 commit `a5726faa`（DEF-NAVBAR-HIGHLIGHT）。它只改 `src/browse.rs`（1 行）與 `src/browse_home.rs`（詳細頁的導覽列反白）。本任務的驗收不含導覽列反白，所以沒有重跑。
- **rc.2 的 `cargo test`：** `docs/releases/v0.5.0-rc.2.log`，lib `812 passed; 0 failed; 4 ignored`，`omniplay` 執行檔 24 passed。

### 帳號實測（2026-12-18，租約 NF-ACCT-1218）

- **執行檔：** `~/.local/bin/omniplay-rc`（v0.5.0-rc.2，sha256 開頭 `06c2093d36dfa860`）。
- **播放：** 18:28～18:30，1 次。`tools/nflease.py run -- tools/headless.sh omniplay-rc browse`，聲音送到 `headless.sh` 的無聲裝置 `nfnull`。設 `NFVIEW_AUDIO_STATS=1` 與 `NFVIEW_UI_LAYOUT=1`。
- **腳本：** 搜尋「愛情怎麼翻譯」，開詳細頁（`page=details open id=81697769`），按 `Enter` 播放接著看的集：第 9 集 `81697783`，從 bookmark 95 秒開始。第 38 秒用面板把音軌換成英語。第 47.5 秒點進度列的 92% 位置，讓片尾倒數自動換到第 10 集 `81697784`。第 10 集播約 60 秒後按 `Q`。
- **license：** `license ok` 2 次，2 集都有 `license released`（`release_ms` 338 與 479）。E123 0 行，`panic` 0 行。
- **第 1 次（18:20）不算數：** 設了 `OMNIPLAY_NO_AUDIO=1`，程式略過換音軌（`audio track=英語 via=menu ignored (no audio)`）。點進度列的座標是舊版面的位置，沒有換集。license 有釋放。
- **判定：** Redo 驗收 3（Netflix 的 `postplay` call 與 `source=seamless`）PASS。

| 項目 | 判定 | 證據 |
|---|---|---|
| `postplay` call 有結果 | PASS | 第 9 集開始時 `[catalog] postplay id=81697783: next=81697784 seamless_ms=10010`。第 10 集開始時 `postplay id=81697784: next=81781107 seamless_ms=5922`。上一次（第 7 節）是 `postplay: none (no postplay)` |
| log 有 `source=seamless` | PASS | `t=52.912 play next start=11 source=seamless seamless_ms=10010` |
| `start` 是 `seamless_ms` 進位，大於 0 | PASS | 10010 ms 進位是 11 秒 |
| 下一集從 `start` 開始 | PASS | `play start position id=81697784 start_s=11 (bookmark)`，`[events] start position=11 ok` |
| 倒數換集 | PASS | `next: play episode=10 via=countdown unattended=0`，`play end id=81697783 via=next license released` |
| 轉場 | PASS | `next transition end id=81697784 ... ms=1891 frames=5 details_draws=0 list_draws=0` |

## v0.5.0-rc.3

- **版本：** v0.5.0-rc.3（`d5867fa3`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `d65df4a29211b955`）
- **判定：** 引用上一節 v0.5.0-rc.2 的結果。
- **日期：** 2026-12-18
- **理由：** rc.2 到 rc.3 只多 1 個 commit `d5867fa3`（DEF-BACK-SHRINK）。它只改 `src/ui.rs`（視窗最大化時不拖動）與 `docs/usage.md`（1 行）。照 `handoff/RC-v0.5.0-pm.md` 第 12 節，沒有重跑。
- **rc.3 的 `cargo test`：** `docs/releases/v0.5.0-rc.3.log`，lib `813 passed; 0 failed; 4 ignored`，`omniplay` 執行檔 24 passed。
