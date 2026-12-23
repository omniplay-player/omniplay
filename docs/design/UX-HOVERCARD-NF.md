# UX-HOVERCARD-NF：展開卡片改讀 DetailModal，畫類型與進度

需求：REQ-UX-004 第 (4) 項、REQ-STY-005。issue #514。做法：lead 決定 157 第 4 點。取代 DEF-HOVERCARD-META（決定 154）的 `details`。

v0.10.0 的卡片讀 `details`，Netflix 沒有類型。網頁版的展開卡片送 `DetailModal`（`docs/qa/NF-OBS-12E16.md` 第 3 項）。本任務讓 Netflix 的卡片讀同一個請求，並照網頁版排成 2 行。

## 1. 資料來源與快取

| 項目 | 規則 |
|---|---|
| 何時讀 | 卡片開始展開（`card open start`）的那 1 格。滑鼠只是經過時不讀。 |
| 讀什麼 | Netflix：只送 1 次 `DetailModal`（新增 `Source::card_modal`）。不送類似影片、預告、選集的請求，也不送 `details`。其他服務（Disney+）：`card_modal` 回 `None`，卡片照現狀讀 `details`。 |
| 卡片端的快取 | 依服務與片子 id（`Model::card_meta`）。首頁重新載入前不再讀。 |
| catalog 端的快取 | `Catalog::detail_modal` 依片子 id 快取 1 小時（`TTL_DETAILS`，和 `details` 相同）。換設定檔時清空。失敗的讀取不快取。 |
| 詳細頁 | 詳細頁的 `detail_more` 也走 `detail_modal`。卡片已讀過同一部片時，詳細頁不再送第 2 次 `DetailModal`，只送後面的類似影片、預告、選集。快取的內容是剛讀回來的樣子，不含預告與選集。 |
| 請求內容 | 不改。`DETAIL_MODAL_ID`、`variables` 都沒動。 |

不為卡片呼叫 `detail_more`。理由：它會再送類似影片、預告、選集，每次展開多 3 個請求。

## 2. 欄位

用 `catalog::title_facts(&modal.entity)` 與 `DetailModal::traits`。

| 卡片項目 | 欄位 |
|---|---|
| 分級框 | `contentAdvisory.certificationValue` |
| 季數（影集） | `numSeasonsLabel`，照服務給的字，例如「2 季」、「迷你影集」 |
| 片長（電影） | `displayRuntimeSec` |
| 高畫質標示 | `playbackBadges[]` 有 HD 值 |
| 類型 | `moodTags[]` 中 `isDisplayable` 為真的 `displayName`，用回覆的順序（`DetailModal::traits`），最多 3 個 |
| 影集或電影 | `__typename`（`Show`、`Movie`）。沒有時用卡片自己的種類 |

沒有介紹文字。某一項沒有資料時，只略過那一項。

Disney+ 的 `details` 照 DEF-HOVERCARD-META：分級、`N 季`、片長、類型，另加 `extra.quality` 的高畫質標示。

## 3. 版面

卡片大小、按鈕位置不變（`card_info_h`）。按鈕下面有 3 個行位：第 1 行（`facts`）、第 2 行（`episode`）、第 3 行（`progress`）。

沒有進度的片子：

| 行 | 內容 |
|---|---|
| 第 1 行 | 種類文字、分級框、季數或片長、高畫質框，由左到右，間距 `FACT_GAP`（8） |
| 第 2 行 | 類型，最多 3 個，用 `・` 隔開，白色。放在集名那行的位置 |

- 種類文字寫「影集」或「電影」，灰色 `CARD_TEXT`，字級 `FONT_CARD_LINE`（16）。網頁版寫「節目」。這裡維持「影集」，資料回來前後的種類文字不變，不閃動。
- 分級框和高畫質框：用詳細頁的框，字級 `FONT_BADGE`（13）、框線 `BADGE_RING`、圓角 `RADIUS_BADGE`。不用服務的品牌配色，框線是中性灰。
- 整行太長時，截在卡片內，不換行。

有進度的片子（影集或電影）：

- 第 1 行只有種類文字（和資料回來前相同）。不畫分級與類型。
- 第 2 行是目前集，第 3 行是進度條，照 REQ-UX-006。

### 3.1 各狀態

| 狀態 | 畫面 |
|---|---|
| 還沒讀到 | 原本的文字，例如「影集」、「電影　1 小時 30 分鐘」。沒有第 2 行 |
| 讀到 | 第 3 節的內容。全部項目都沒有資料時，用原本的文字 |
| 讀取失敗 | 原本的文字。log 印 1 行，首頁重新載入前不再讀 |
| 影集的目前集還在讀 | 第 1 行用原本的文字，第 2 行空白。目前集回來後，有進度就畫進度，沒有進度就畫第 3 節的內容。這樣第 1 行只換 1 次 |

資料回來前後，卡片、按鈕、進度條的位置都不變。只有文字行換內容。

### 3.2 DEF-RELOGIN-DETAIL

卡片的 `NotLoggedIn` 不開重新登入畫面。照舊：記為失敗，log 1 行，詳細頁開啟時才處理。

## 4. log

不印片名。

- 送出：`card details request service=<服務> id=<id>`
- 讀到：`card details ready service=<服務> id=<id> maturity=<yes|no> seasons=<yes|no> hd=<yes|no> genres=<數量>`
- 失敗：`card details failed service=<服務> id=<id> (<錯誤>)`
- 設 `NFVIEW_UI_LAYOUT=1` 時：`[ui] card facts id=<id> text=<第 1 行> genres=<第 2 行>`。分級寫成 `[13+]`，高畫質寫成 `[高畫質]`。
- 假資料（`browse --fake`）：Netflix 的卡片讀取印 `[fake] detailmodal id=<id>`，每部片 1 次。詳細頁之後不再印。

## 5. 測試

| 驗收 | 測試 |
|---|---|
| 1、5：請求次數 | `catalog::card_modal_cached_for_details_page`（同一部片只送 1 次，詳細頁不再送，換片、失敗不快取）。`browse::card_details_once_and_home_clears`（`details` 一律失敗，Netflix 卡片照樣讀到）。`browse::card_details_not_for_mouse_passing`（滑鼠經過不讀，展開 2 次讀 1 次） |
| 2：文字 | `browse_home::card_line_parts`、`card_meta_from_modal`、`browse::card_details_once_and_home_clears` |
| 3：有進度 | `browse::card_text_progress_has_no_meta` |
| 4：高度不變 | `browse_home::card_line_keeps_layout`、`card_genres_second_line`（卡片外框與按鈕相同，第 2 行在集名的行位） |
| 7：登入 | `browse::card_details_not_logged_in_no_screen`（原有） |
