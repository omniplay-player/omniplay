# APPLETV-CATALOG 驗收紀錄（#1043，PR #1099）

- 執行檔：main `aa6524a4` 的 release build。
- 日期：2026-12-27。
- 執行者：qa。
- 方式：真實的 `browse`（已登入 Apple TV），經 `tools/headless.sh` 執行，只開首頁，不播放。
- 網頁版對照：測試瀏覽器 9339，不加 `--play`，不領租約。CDP 只記路徑、欄位名稱、型別、長度與數量。
- 結論：驗收 4 的排數與卡片數通過。真實回應的排名稱欄位和實作不同，判定 Redo（實作規則第 4 點）。

## 1. 驗收 4：首頁的排與卡片

指令：`tools/headless.sh <aa6524a4 的執行檔> browse`。開 27 秒，用 `q` 結束，exit 0。

log 原文：

```
[appletv] web token ok=1
[appletv] home region=tw
[appletv] home login=1 rows=10
[browse] t=3.353 billboard service=appletv none
[browse] t=3.353 section=appletv ready title=Apple TV rows=10
[browse] t=3.353 page=home ready ms=3346 rows=10 min_items=3
```

- 排數：10。條件是至少 3 排。通過。
- 每排的卡片數：最少 3 張（`min_items=3`）。條件是每排至少 1 張。通過。
- 沒有 `[appletv] home:` 的錯誤行。沒有 `home page: parameters`。
- 排的順序：程式照 `shelves[]` 的順序建排，沒有重排。網頁版的回應有 10 個 shelf，每個都有卡片（見第 2 節），數量和 `rows=10` 相同。
- 這台的設定是合併模式。合併模式的「繼續觀看」只合併了 Netflix、Disney+ 與本機紀錄：`merged row name=繼續觀看 netflix=13 disney=20 local=9 cards=33`。Apple TV 的接續觀看排沒有合併進來，原因見第 2.2 節。

## 2. 給 qa 的待觀察項目（真實回應）

網頁版從片子頁點「首頁」連結後，送出 1 次 `GET tv.apple.com/api/uts/v3/canvases/channels/tvs.sbd.4000`，狀態 200。這和程式的 `HOME` 路徑相同。直接開 `/tw` 時，網頁版不送這個請求。這時首頁資料在 HTML 的 `serialized-server-data` 裡。它的格式不同，我不拿來比對。

### 2.1 `data.canvas.shelves[]`：和實作相同

- `data.canvas.shelves` 是陣列，有 10 個 shelf。
- 每個 shelf 的欄位：`cachingPolicy`、`displayType`、`header`、`id`、`items`、`metrics`、`url`。
- 10 個 shelf 都有 `id`。
- 每個 shelf 的卡片數：10、3、8、10、10、20、5、20、20、5。每張卡片都有 `id`、`title`。
- 卡片的 `type`：`Movie`、`Show`、`Episode` 3 種。

### 2.2 shelf 的 `title`：和實作不同（Redo）

- 10 個 shelf 都沒有最上層的 `title`。
- 排名稱在 `header.title`，10 個 shelf 都有，長度 3 到 17 個字元。
- 實作用 `text(s, "title").unwrap_or_default()`，所以 10 排的名稱都是空字串。[推論] 選片畫面的 Apple TV 排沒有標題文字。合併模式用排名稱合併，所以 Apple TV 的接續觀看排沒有合併進「繼續觀看」。
- 各 shelf 的 `displayType`：`epicStage`、`upNextLockup`、`brick`、`chart`、`chart`、`lockup`、`epicShowcase`、`lockup`、`lockup`、`epicShowcase`。

### 2.3 `images.*`：網址樣板相同，選圖的結果要確認

- 每張卡片都有 `images`（不含 `images` 的卡片：0 張）。
- 每個圖片物件的欄位：`height`、`isP3`、`joeColor`、`supportsLayeredImage`、`url`、`width`。
- 網址樣板的代號：`{w}`、`{h}`、`{c}`、`{f}`。`contentLogo` 只有 `{w}`、`{h}`、`{f}`。實作的替換方式可以處理這 2 種。
- 卡片的 `images` 名稱與張數：

| 名稱 | 張數 | 寬高比（張數） |
|---|---|---|
| `shelfItemImage` | 101 | 1.78（3）、0.67（61）、0.46（37） |
| `transitionImage` | 88 | 1.33（88） |
| `shelfImageBackground` | 81 | 1.78（71）、1.33（10） |
| `contentLogo` | 42 | 1.72 到 5.84 |
| `posterArt` | 23 | 1.78（3）、0.67（20） |
| `shelfImageBackgroundTall` | 10 | 0.46（10） |
| `showPosterArt` | 3 | 0.67（3） |

- 沒有 `coverArt` 開頭的名稱，所以實作的「cover 優先」不會用到。
- 我用實作的規則（最接近 16:9）重算了 111 張卡片會選的圖：

| 名稱 | 張數 |
|---|---|
| `shelfImageBackground` | 76 |
| `transitionImage` | 17 |
| `shelfItemImage` | 8 |
| `contentLogo` | 7 |
| `posterArt` | 3 |

- [推論] `contentLogo` 是片名標誌圖，不是劇照。這 7 張卡片可能只顯示片名標誌。`transitionImage` 的 17 張是 4:3 的圖。這 2 項是否要改，交 pm 與 designer 判斷。本次沒有截真實服務的畫面。

### 2.4 首頁 HTML 的 `utsk`

- `/tw` 的 HTML 有 2 處 `utsk`，值只有 1 種。
- 程式沒有出現 `home page: parameters`。

### 2.5 `treatment` 與 `x-apple-ab`、`x-apple-abc`

- 網頁版這次的首頁請求，查詢參數名稱有 7 個：`caller`、`locale`、`pfm`、`sf`、`utscf`、`utsk`、`v`。沒有 `treatment`。
- 標頭名稱有 7 個：`authorization`、`media-user-token`、`referer`、`sec-ch-ua`、`sec-ch-ua-mobile`、`sec-ch-ua-platform`、`user-agent`。沒有 `x-apple-ab`、`x-apple-abc`。
- 這和程式不送這 3 項的做法相同。

## 3. log 的內容

- `[appletv]` 的 log 行只有上面 3 行，沒有 cookie、token 的值，也沒有網址的查詢值。
- 我的 log 過濾把 40 字元以上的字串換成 `<long>`，共換了 5 處。5 處都是 `[browse] progress` 行的片子 id，不是 Apple TV 的行。

## 4. 沒有做的項目

- 驗收 0a 的 `license released`：依 pm 留言改在 #1044 做。
- 真實服務的畫面截圖：規則不允許。

## 5. 要修的項目（Redo）

1. 排名稱改讀 `header.title`。最上層沒有 `title`。
2. 卡片圖的選法：實作會選到 `contentLogo` 與 4:3 的 `transitionImage`。要不要排除，交 pm 決定。

## 6. Redo 驗收（PR #1112，main `0203fc00`）

- 執行檔：main `0203fc00` 的 release build。
- 方式：真實的 `browse`（已登入 Apple TV），經 `tools/headless.sh` 執行，不播放。開 34 秒，用 `q` 結束，exit 0。
- 網頁版對照：測試瀏覽器 9339，不加 `--play`，不領租約。用第 2 節的方法再讀 1 次首頁回應。
- 結論：第 1、4、5 項照 log 判定。第 2、3 項照真實回應與 Redo 的程式判定通過。本次沒有截真實服務的畫面，所以沒有直接看到排名稱與卡片圖。

### 6.1 驗收 4：排與卡片

```
[appletv] home region=tw
[appletv] home login=1 rows=10
[browse] t=3.129 page=home ready ms=3123 rows=10 min_items=3
```

- 10 排，每排最少 3 張卡片。通過。
- 沒有 `[appletv] home:` 的錯誤行。

### 6.2 排名稱

- Redo 的程式先讀 `header.title`，沒有時才讀 `title`。
- 這次的真實回應有 10 個 shelf。10 個都有 `header.title`，長度是 8、16、17、10、8、3、9、6、4、9。最上層都沒有 `title`。
- [推論] 10 排都有名稱，和網頁版的 `header.title` 相同。
- `NFVIEW_UI_LAYOUT` 的 `layout home` 行只有排名稱的位置，沒有文字。排名稱是空字串時，這行也一樣有位置。所以這行不能證明有名稱。

### 6.3 卡片圖

- Redo 的程式排除 `contentLogo`。
- 這次的真實回應有 111 張卡片。我照 Redo 的規則重算每張會選的圖：

| 名稱 | 張數 |
|---|---|
| `shelfImageBackground` | 78 |
| `transitionImage` | 20 |
| `shelfItemImage` | 10 |
| `posterArt` | 3 |
| `contentLogo` | 0 |

- 原本選到 `contentLogo` 的 7 張，改選其他圖（`shelfImageBackground` 加 2、`transitionImage` 加 3、`shelfItemImage` 加 2）。每張卡片都選到圖，沒有「沒有海報」的卡片。
- 4:3 的 `transitionImage` 仍有 20 張。這項沒有在 Redo 的範圍內。

### 6.4 合併模式的「繼續觀看」（不算驗收）

```
[ui] merged row name=繼續觀看 netflix=13 disney=20 local=8 cards=33
```

- Apple TV 的接續觀看排沒有合併進來。
- 這行只有 `netflix`、`disney`、`local` 3 個欄位，沒有 Apple TV 的欄位。
- 網頁版這 1 排的 `header.title` 是 16 個字元，不是「繼續觀看」。

### 6.5 log 的內容

- `[appletv]` 的 log 行只有 `web token ok=1`、`home region=tw`、`home login=1 rows=10` 3 行。沒有 cookie、token 的值，也沒有網址的查詢值。
