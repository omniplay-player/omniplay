# qa 觀察：Netflix 網頁版的預告（NF-OBS-NEXT 第 18～20、22～26 項）

- **來源：** `handoff/NF-OBS-NEXT-pm.md` 第 18～20、22～26 項。研究文件 `docs/ux-flow/research-trailer.md` 第 7 節的 T-1～T-3。sa 的 `handoff/UX-TRAILER-BTN-obs-sa.md` A～E。
- **日期：** 2026-12-18 18:44～18:49，第 24、26 項在 18:53～18:56 補做。租約 `NF-ACCT-1218`。
- **瀏覽器：** lead 開的測試瀏覽器（CDP `127.0.0.1:9336`，無頭，`--mute-audio`）。設定檔 #2。
- **操作：** 照 lead 的回覆（`qa-nf-acct-1218-q1-reply.md` 第 2 點），用 `Input.dispatchMouseEvent`、`Input.dispatchKeyEvent` 與 `Page.navigate`。沒有按正片的播放、加入清單、評分。
- **同時播放：** 3 段依序做，間隔 60 秒。這時使用者在 `w1A:pBV` 播 Disney+，lead 同意繼續（名額分開）。omniplay 在 18:43 之後沒有播放。
- **記錄方式：**
  - 網路：`Network.requestWillBeSent` 只記路徑（不含查詢參數）、方法、狀態碼、GraphQL 的 `operationName`。沒有讀 header 與 cookie。
  - 回應：`DetailModal` 與 `MiniModalQuery` 的回應只記名稱含 `promo`、`trailer`、`supplemental` 的欄位路徑與型別。
  - 影片：`<video>` 的 `videoWidth`、`videoHeight`、`mediaKeys` 有沒有設定。頁面開啟前用 `Page.addScriptToEvaluateOnNewDocument` 記錄 `MediaSource.addSourceBuffer` 的類型、`requestMediaKeySystemAccess` 的金鑰系統，與 `encrypted` 事件的次數。
  - 不截圖。不記片名以外的帳號資料。
- **時間：** 下面的秒數從各段腳本開始算。

## 結果摘要

- 3 種預告（卡片停留、詳細視窗、「預告及更多資訊」區塊）的 `<video>` 都**沒有加密**：`mediaKeys` 都是 false，`encrypted` 事件 0 次。
- 網頁版有呼叫 `requestMediaKeySystemAccess("com.widevine.alpha")`，但預告的 `<video>` 沒有接上 MediaKeys。
- 預告 id 的欄位：`MiniModalQuery` 與 `DetailModal` 的 `unifiedEntities[].promoVideo`，鍵是 `__typename`、`computeId`、`id`、`offset`、`video`。「預告及更多資訊」區塊的資料是 `unifiedEntities[].supplementalVideosList`（`edges`、`pageInfo`），另有 GraphQL `DetailModalTrailers`。
- 網頁版沒有獨立的 license 請求路徑（`/license`、`pbo_licenses` 都是 0 次）。網頁版用 `/msl/playapi/cadmium/licensedmanifest/1`。它的本文 qa 沒有讀，裡面有沒有 license 的挑戰 **[不確定]**。

## 第 18 項（T-1）：滑鼠停在一般排的卡片

- 操作：
  1. 開首頁，捲到第 5 排（「重新回味」）。
  2. 滑鼠停在第 2 張（16.83 秒），停 15 秒。
  3. 移開（32.2 秒），再等 10 秒。

| 記錄 | 結果 |
|---|---|
| (1) 預告 id 的欄位 | `MiniModalQuery` 23 次，`unifiedEntities[].promoVideo`（`computeId`、`id`、`offset`、`video`）。另有 `eventPromoVideosByState` |
| (2) manifest 的次數 | 停留前：`licensedmanifest` 3 次（12.15、14.2、15.29 秒，首頁開啟後）。停留後：`/playapi/cadmium/manifest/1`（沒有 `msl`、沒有 `licensed`）1 次（19.05 秒，停留後 2.2 秒），`licensedmanifest` 1 次（21.61 秒） |
| (3) license 請求 | 獨立的 license 路徑 0 次 |
| (4) 移開後 10 秒內的 release | 0 次（路徑含 `release` 的請求 0 次） |
| (5) `<video>` 的解析度 | 停留中 1280x720，播放中（`paused=false`），`src` 是 `blob:`。移開 10 秒後頁面沒有 `<video>` |
| (6) 編碼與加密 | `addSourceBuffer` 的類型：`video/mp4; codecs="avc1.640028"`、`av01.0.08M.10`、`av01.0.09M.10`、`av01.0.04M.08`、`audio/mp4;codecs=mp4a.40.5`（整個文件累計，哪個是預告的沒有分開）。`mediaKeys=false`，`encrypted` 0 次 |

- 停留時出現預告的視窗（`mini_modal=true`）。

## 第 19 項（T-2）：電影的詳細視窗

- 操作：`Page.navigate` 到 `/title/81365135`（電影），停 14 秒，按 `Esc` 關閉，再等 10 秒。

| 記錄 | 結果 |
|---|---|
| manifest 的次數 | 開啟後 1.8 秒 `manifest` 1 次（8.86 秒），之後 `licensedmanifest` 3 次（11.79、12.42、13.37 秒） |
| license 請求 | 獨立的 license 路徑 0 次 |
| `<video>` | 1280x720，播放中，`mediaKeys=false`，`encrypted` 0 次 |
| 關閉後 | 回到 `/browse`，頁面沒有 `<video>` |
| `promoVideoId` 和 `<video>` 來源是否對應 | 未觀察。`<video>` 的來源是 `blob:`，看不到 id |
| license 是預告的還是正片的 | 未觀察。`licensedmanifest` 的本文 qa 沒有讀，看不到 `viewableId` |

- **[不確定]** qa 的推測：預告用沒有 `licensed` 的 `manifest`（停留與開詳細視窗後約 2 秒各 1 次），`licensedmanifest` 是預先為正片取的。要讀 `manifest` 與 `licensedmanifest` 的請求本文（`viewableIds`）才能確認。

## 第 20 項（T-3）：點「預告及更多資訊」區塊的預告

- 操作：
  1. 開影集 `/title/81697769`，捲到「預告及更多資訊」區塊。
  2. 點第 1 個項目（37.31 秒），播 30 秒。
  3. 按播放畫面的返回鍵（74.15 秒）。

| 記錄 | 結果 |
|---|---|
| 網址的 id | `/watch/82616387` |
| `<video>` | 1920x1080，播放中，`mediaKeys=false`，`encrypted` 0 次 |
| 請求 | 點了以後：`PlaybackStartData`（39.01 秒）、`licensedmanifest` 1 次（39.92 秒）、`PlayerMetadataData`、`PlayerMetadataTrackIds`、`CLCSInterstitialPlaybackAndPostPlayback`。獨立的 license 路徑 0 次。`memberapi/release/pathEvaluator` 3 次，這是 Falcor 的路徑，不是 license 的 release |

## 第 22 項（A）：預告入口的位置

- 影集 81697769 的詳細視窗。上方的按鈕列是「接續播放」、「我的口袋名單」、「評分」、「開啟音訊」，**沒有預告按鈕**。
- 入口是「預告及更多資訊」區塊（`data-uia=trailersAndMore--wrapper`）。
- 區塊的順序（頁面的 y 座標）：「集數」763 → 「類似影片」2215 → **「預告及更多資訊」3358** → 「關於《…》」3636。是第 3 個區塊，在集數清單的下面。

## 第 23 項（B）：入口的樣式

| 項目 | 值 |
|---|---|
| 區塊寬度 | 769 px（視窗 1280 寬時） |
| 區塊標題 | 字級 24px（`trailersAndMore--header`，高 35） |
| 項目的縮圖 | 242x137 |
| 項目的標題 | 字級 16px |
| 上方按鈕（對照） | 「接續播放」124x40，圓角 4px，白底黑字 16px。圓形按鈕 38x38，圓角 50%，底色 `rgba(42, 42, 42, 0.6)`，白字 |

- 滑鼠停留時的變化：未觀察（腳本沒有停在項目上量樣式）。

## 第 24 項（C）：預告結束

- 按返回：回到同一部的詳細視窗（`/title/81697769`，詳細視窗開著）。
- 預告播完：18:53 另做 1 次，同一個預告 `82616387`，長度 108.6 秒。
  - 播完後回到同一部的詳細視窗（`/title/81697769`，詳細視窗開著）。
  - 這時頁面有 1 個 `<video>`。

## 第 25 項（D）：觀看進度

- 主播放鍵的 `aria-label`：播預告前「播放」，返回後「播放」，沒有改變。
- 同一個視窗在第 19 項時，按鈕文字是「接續播放」。這部片 qa 在 18:28 用 omniplay 播過第 9、10 集。
- 「繼續觀看」排有沒有改變：未觀察。腳本用連結的 id 讀，網頁版的卡片沒有帶 id 的連結，前後都讀到 0 個。

## 第 26 項（E）：預告的播放畫面

- 18:53 另做 1 次：點預告後第 6 秒移動滑鼠，讓控制列出現，再讀 `data-uia`。
- 控制列的按鈕：`control-nav-back`、`control-flag`、`control-play-pause-pause`、`control-back10`、`control-forward10`、`control-volume-off`、`control-audio-subtitle`、`control-speed`、`control-fullscreen-enter`。
- **沒有**下一集按鈕、選集清單、跳過按鈕。
- 第 1 次（18:47）點了以後第 8 秒讀，滑鼠沒有移動，控制列隱藏，讀到 0 個。

## 補做：第 19、23、25 項（2026-12-18 19:37～19:39，租約 `NF-PINOT-REDO`）

- **操作：**
  1. 開 `/browse`，讀「繼續觀看」排的卡片名稱。
  2. 開 `/title/81697769`，捲到「預告及更多資訊」區塊。
  3. 滑鼠移到第 1 個項目，讀樣式。
  4. 點這個項目，播 30 秒，按 `Esc` 與返回。
  5. 開 `/browse`，再讀「繼續觀看」排。
- 沒有按正片的播放、加入清單、評分。lead 同意排在最後做（`qa-pinot-redo-lease.md`）。
- 腳本第 1 次執行時，結果在寫檔前出錯，沒有留下資料。預告已播了約 30 秒。19:38 重做 1 次，下面是第 2 次的結果。所以預告共播了 2 次。

### 第 19 項：`viewableIds` 和 `promoVideo.id` 是否相同

- 只比對 id 是否相同，沒有記 id 的值。

| 請求 | 次數 | 本文 | 結果 |
|---|---|---|---|
| `/playapi/cadmium/manifest/1`（開詳細視窗後約 11 秒） | 1 | JSON，4580 bytes。上層鍵 `version`、`url`、`id`、`languages`、`params`、`common`。`params` 有 `viewableId`（1 個） | `viewableId` 和 `DetailModal` 回應的 `promoVideo.id` **相同**，和這部片的 id（81697769）不同 |
| `/msl/playapi/cadmium/licensedmanifest/1` | 10 | 第 1 個字元是 `{`，但不能整份當成 1 個 JSON 解析（MSL 的格式） | 讀不到 `viewableIds` |

- `DetailModal` 的回應中有 2 個 `promoVideo.id`。
- 結論：沒有 `licensed` 的 `manifest` 是預告的。`licensedmanifest` 的內容 qa 讀不到，是不是正片的 **[不確定]**。

### 第 23 項：滑鼠停在預告項目時的樣式

- 項目：`data-uia=titleCard--container`，242x175。

| 樣式 | 滑鼠在外面 | 滑鼠停在項目上（0.9 秒後） |
|---|---|---|
| `transform` | `none` | `none` |
| `opacity` | 1 | 1 |
| 底色 | 透明 | 透明 |
| 外框、`outline`、陰影 | 沒有 | 沒有 |
| 游標 | `pointer` | `pointer` |
| 看得到的子元素 | 10 個（`svg` 1 個） | 11 個（`svg` 1 個） |

- 縮圖本身的樣式也沒有改變。
- 停留時多出 1 個看得到的子元素。它是哪個元素，qa 沒有記 **[不確定]**。

### 第 25 項：「繼續觀看」排

- 卡片名稱（前後相同）：德魯納酒店、愛情怎麼翻譯？、Do Do Sol Sol La La Sol、兒子的戰爭、《福音戰士新劇場版：破》、我想成為影之強者！、金牌救援：Stove League。前後各有「看前面的影片」與「看更多影片」2 個按鈕。
- 播預告前與播完回到首頁後，順序與內容都相同。
- 第 1 次執行也播了預告，所以「播預告前」是第 1 次播完以後的狀態。
- 結論：播預告 30 秒不會把這部片加進「繼續觀看」排，也不會改變順序。

## 原始資料

- qa scratchpad 的 `nfa/web_trailer.mjs`、`nfa/web_t4.mjs`、`nfa/tr-t1.json`～`nfa/tr-t4.json`（本機，沒有 commit）。
