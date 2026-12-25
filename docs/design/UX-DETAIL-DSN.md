# UX-DETAIL-DSN：Disney+ 詳細頁版面照 Netflix

需求：REQ-UX-092～095。issue #686 與 pm 留言（lead 決定 196）。版面沿用現有詳細頁（`UX-DETAIL-FILL.md`、`UX-DETAIL-SIMILAR.md`、`UX-DETAIL-LINKS.md`），本文件只寫 Disney+ 多出或不同的部分。顏色、字級、間距沿用現有值，不用服務的品牌外觀。

## 1. 左欄

| 行 | 內容 | 來源（`visuals.metastringParts`） |
|---|---|---|
| 1 | 年份、長度（電影）或「N 季」（影集）、解析度標記（有框） | `releaseYearRange.startYear`、`runtime.runtimeMs`、`seasonsAvailable`、`audioVisual.flags[]` |
| 2 | 分級（有框）、內容說明 | `ratingInfo.rating.text`、`ratingInfo.advisories[]` |
| 下方 | 簡介 | `details` 容器 |

- 年份與季數是字串，數字也接受。
- 解析度標記只顯示 1 個：`uhd`，沒有才用 `hd`。文字用該項的 `tts`。其他標記不顯示。
- 內容說明有項目才顯示，多項用「、」接起來。項目的結構沒有觀察到（觀察的回應是 0 項）。
- 缺的欄位不畫，不留分隔符號。

## 2. 右欄

來源是 `details` 容器的 `visuals.credits[]`（`heading`、`items[].displayText`）與 `metastringParts.genres.values[]`。

| 狀態 | 顯示 |
|---|---|
| 有 `credits[]` | 前 2 組，每組 1 行：`heading` 原文（已帶冒號）加前 3 個名字，依服務的順序 |
| 某組多於 3 個名字 | 該行後面接「更多」（白色斜體） |
| 有類型 | 接在各組下面：「類型：」加全部類型 |
| 都沒有 | 右欄不顯示 |

- 名字沒有 id：不是連結，沒有底線，游標不變，`Tab` 不停。
- 點任一個「更多」平滑捲到「關於」。`Tab` 與焦點框只用第 1 個「更多」。

## 3. 按鈕列

沒有「＋」（REQ-UX-095）。後面的按鈕往左移。不送任何片單寫入的請求。

## 4. 下方區塊

順序：集數（影集）→「類似影片」→「預告及更多資訊」→「關於」。

- Disney+ 的「類似影片」在預告上面（驗收第 2 點）。`Tab` 的順序相同。Netflix 維持預告在上面。
- 「類似影片」的卡片是頁面中 `style.name` 為 `standard_art` 的容器的 `items[]`，版面與 Netflix 相同（每列 3 張）。點卡片開那部片的詳細頁。沒有容器或 `items[]` 是空的：不顯示，不送請求。
- 「關於《片名》」列全部組的全部名字，再列類型。

## 5. log

- `[disney] details fields year=<yes|no> runtime=<yes|no> seasons=<yes|no> quality=<yes|no> advisories=<n> genres=<n> credit_groups=<n> credit_names=<n>`
- `[disney] similars n=<n> (from the page, no request sent)`

只印有無與數量。`--fake` 不經過 `disney_catalog`，不印這 2 行。
