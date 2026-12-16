# qa 觀察：UX-OBS-2（Netflix 網頁版補觀察）

- **交接單：** `wt/lead-build/ux-obs-2.md`（第 1～9 項），lead 回覆 `qa-ux-obs-2-reply.md`。
- **日期：** 2026-12-17 02:36～02:57
- **租約：** Netflix 主租約 `UX-OBS-2`（02:36:01～02:57 歸還）。
- **瀏覽器：** Netflix 測試瀏覽器 CDP 9336，無頭顯示，`--mute-audio`。腳本另外設 `<video>.muted = true`。
- **腳本：** qa scratchpad 的 `uxobs/web_obs2.mjs`（階段 `player`、`arrow`、`keys`、`season`、`orig`、`wide`、`movie`）、`uxobs/web_nav.mjs`（`n2`、`n3 --no-idle`）。
- **記錄：** 輸出先在記憶體掃描，9 次都是 0 筆命中。片名、設定檔名稱、帳號資料不記。截圖與卡片圖只留在 scratchpad，寫完報告後刪除。
- **其他程序：** 使用者的 `omniplay-dev browse`（PID 22373）執行中，沒有停止它。

## 和計畫不同的地方

- **順序：** lead 的順序是 player 放最後。第 9 項（電影）要在 player 後間隔 300 秒。到期前 13 分鐘（03:03）以後不開始播放。所以先做 player（02:39），間隔中做不播放的階段，再做 movie（02:51）。
- **設定檔畫面：** 第 1 次開 `/browse` 停在設定檔畫面。用 `web_gate2.mjs` 點第 2 個設定檔（omniplay 用的設定檔），和 DSN-ACCT-1 相同。沒有切換到其他設定檔。
- **重跑：** player 第 1 次沒有找到影集視窗（等待時間太短），改等 3 秒後重跑。arrow 重跑 2 次（右箭頭要滑鼠移到排上才出現）。movie 第 1 次在首頁的前 6 排只找到影集，改從頂端列「電影」頁選片後重跑。這 3 個重跑都沒有播放。

## 結果

### 1. 排末的箭頭

- 排內的元件：`carousel-scroller`、`carousel-hawkins-left-button`、`carousel-hawkins-right-button`、`carousel-hawkins-right-button-peek-scrim`。
- 開頭時左箭頭不顯示。右箭頭在滑鼠移到排上之後才顯示。
- 連續點右箭頭 40 次：每次畫面內的 4 張卡片換 3 張（第 1 次換 2 張，第 39 次換 2 張）。40 次都有變化，沒有停下來。
- 40 次內沒有回到和開頭相同的 4 張。排是否循環：**[不確定]**。
- 點過右箭頭後，左箭頭顯示。

### 2. 排內方向鍵的欄位置

- `Tab` 15 次，焦點到第 1 排第 3 張卡片（排內序號 2）。
- 下鍵 1 次：焦點不動（第 1 排第 3 張），頁面往下捲 40 px。
- 上鍵 1 次：焦點不動，頁面捲回原位。
- 右鍵 2 次：焦點不動，排不捲動，頁面不捲動。
- 結論：網頁版的方向鍵不在卡片之間移動焦點，只捲動頁面。卡片之間只能用 `Tab`。

### 3. 播放器按鈕與片尾倒數

- 影集：「繼續觀看」第 1 張（視窗有 `episode-selector`）。從視窗的 `play-button` 播放。
- 控制列（移動滑鼠後）：

| 位置 | `data-uia` |
|---|---|
| 左上 | `control-nav-back` |
| 右上 | `control-flag` |
| 左下 | `timeline-knob`、`control-play-pause-pause`、`control-back10`、`control-forward10`、`control-volume-off` |
| 右下 | `control-next`、`control-episodes`、`control-audio-subtitle`、`control-speed`、`control-fullscreen-enter` |

- 跳到片尾前 40 秒（片長 3573 秒，跳到 3533 秒）。
- 一般播放時右下就有 `control-next`（下一集按鈕）。
- 片尾倒數：3565 秒（片尾前 8 秒）出現 `watch-credits-seamless-button` 與 `next-episode-seamless-button-draining`。
- 3570 秒左右自動換下一集。換集後 `currentTime` 從 32 秒開始（下一集片長 3684 秒）。網址仍是 `/watch/<id>`。
- 播放 51 秒後開 `about:blank` 離開。播放中的 `<video>`：0。離開後 10 秒內沒有看到 release 請求（整個階段 release 路徑 5 次）。

### 4. 季選單：**[不確定]**

- 開 1 部影集的視窗。集清單 10 集。
- 腳本找季選單時，點到 `titleCard--container`（集的卡片），開始播放。腳本在 1.2 秒內開 `about:blank`（`unplanned_watch=1`）。
- 季選單的元件、開啟方式、選項數都沒有取得。沒有重跑（R-UXNAV 規則：進了播放頁就停止該階段）。

### 5. n2 重跑（O-1～O-5）

- 5 個頁面（節目、電影、最新熱門、我的 Netflix、按照語言瀏覽）各開 2 次（點頂端列與直接開網址）。
- 開頁的請求沒有 `pageId`（每頁 `open=0`）。只有首頁往下捲時，`FetchMoreSections` 送出 2 次。
- 4 個比較的結果：

| 比較 | 結果 |
|---|---|
| UUID 的版本位元與長度 | **[不確定]**：開頁時沒有 `pageId` |
| 同一頁重開 2 次 | **[不確定]**：沒有值 |
| 不同頁之間 | **[不確定]**：沒有值 |
| `FetchMoreSections` 和開頁時 | **[不確定]**：開頁時沒有值 |

- 頁面的資料在網頁的內嵌腳本（找到 `ROOT_QUERY`，沒有解析）。
- 點「我的 Netflix」與「按照語言瀏覽」後，路徑都是 `/browse`。**[不確定]**：點選可能沒有導覽成功。

### 6. O-7 圖片參數（n3 重跑）

- 首頁往下捲 15 格：請求 18 個，其中 `FetchMoreSections` 2 個，`MiniModalQuery` 16 個。
- `FetchMoreSections` 的圖片參數變數（只記名稱）：`imageParamsForStandardBoxart`、`imageParamsForStandardBoxartHighRes`、`imageParamsForContinueWatchingBoxart`、`imageParamsForContinueWatchingBoxartHighRes`、`imageParamsForRankedBoxart`、`imageParamsForBillboardLogo`、`imageParamsForBrandLogo`、`imageParamsForHorizontalBillboardBackground`、`imageParamsForVerticalBillboardBackground`，以及另外 20 個 `imageParamsFor` 開頭的變數，共 29 個。
- `MiniModalQuery` 與 `DetailModal` 的圖片變數：`opaqueImageFormat`、`transparentImageFormat`、`includeCroppedLogo`、`artworkContext`。
- 通知鈴：點後 10 秒內 0 個請求。
- 停留 15 分鐘的部分沒有做（2026-12-16 已做）。

### 7. O-8 自製片

- 節目頁 12 張卡片圖（3 排，每排 4 張）。
- 卡片的角標元素：0 張。卡片圖上的服務標誌：0 張。
- 片名字樣：12 張都有（圖上印片名）。
- 12 張中哪幾張是自製片：**[不確定]**（卡片上沒有標示）。

### 8. 寬視窗的頂端列

- 視窗改成 1920×1080（內容區 1888×951）。

| `data-uia` | 路徑 | 文字 | 看得到 |
|---|---|---|---|
| `nav-home` | `/browse` | 首頁 | 是 |
| `nav-series` | `/browse/genre/<n>` | 節目 | 是 |
| `nav-movies` | `/browse/genre/<n>` | 電影 | 是 |
| `nav-games` | `/games` | 遊戲 | 是 |
| `nav-latest` | `/latest` | 6 個字 | 是 |
| `nav-myProfile` | `/browse/my-list` | 我的 Netflix | 是 |
| `nav-audioSubtitles` | `/browse/original-audio` | 按照語言瀏覽 | 是 |

- 「我的頁面」之類的項目：`nav-myProfile`（文字「我的 Netflix」，路徑 `/browse/my-list`）。
- 我的清單頁：6 排，標題 14 個。沒有「看過的預告」排。
- 做完改回 913×901，內容區 913×901。

### 9. 電影播完的反應（REQ-BRW-022 (4)）

- 從頂端列「電影」頁第 1 排第 1 張開視窗（沒有 `episode-selector`）。從 `play-button` 播放，片長 7141 秒。
- 跳到片尾前 20 秒。1 秒後已經是播完畫面。播放 48 秒後開 `about:blank` 離開。
- 播完畫面（02:52）：
  - 網址仍是 `/watch/<id>`。沒有回到詳細視窗或首頁。
  - 左上：「返回瀏覽」（`postplay-back-to-browse`）。
  - 左上的小視窗：剛播完的電影縮小播放片尾名單，下方是片名與評分按鈕（`postplay-rating-container`、`postplay-thumbs-*`）。
  - 全畫面背景：推薦另 1 部片（服務的自製片）。右下有片名、說明與 2 個按鈕：「播放第 1 季第 1 集」（`postplay-background-play`）與「預告將在 3 秒後播放」（`postplay-background-play-trailer`、`countdown-timer`）。
  - 約 10 秒後背景開始播預告（`<video>` 從 2 個變 1 個，`currentTime` 從 0 開始增加）。按鈕變成「播放第 1 季第 1 集」與「詳情」（`postplay-background-info`）。
  - 到 39 秒都停在這個畫面。沒有自動播放推薦的片。
- 離開後 10 秒內沒有看到 release 請求（整個階段 release 路徑 3 次）。播放中的 `<video>`：0。

## 每個階段結束時

| 階段 | 結束時的網址 | 播放中的 `<video>` | 進了播放頁（非預期） |
|---|---|---|---|
| player | `about:blank` | 0 | 0 |
| arrow、keys、orig、wide | `about:blank` | 0 | 0 |
| season | `about:blank` | 0 | 1（1.2 秒內離開） |
| movie | `about:blank` | 0 | 0 |
| n2、n3 | `about:blank` | 0 | 0 |

- 網址路徑含 `license` 的請求在每個階段都有（7～60 次），沒有播放的階段也有。可能是預覽影片的請求 **[不確定]**。
