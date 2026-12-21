# UX-DETAIL-SIMILAR：詳細頁的「類似影片」區塊

需求：REQ-UX-012（「類似影片」部分）、REQ-UX-081（區塊順序）、REQ-UX-078（卡片的欄位與長度寫法）。issue #414。

來源：

- 使用者的網頁版截圖（`wt/lead-build/similar-web-1220.png`、`wt/lead-build/detail-align-1220-sa-pm.md`）。
- 請求：`docs/qa/NF-OBS-1220.md` 第 49 項。卡片元素：第 50 項。欄位：`docs/qa/NF-OBS-1219.md` 第 43 行。
- lead 的同步留言（issue #414）：design-210 的 UX-DETAIL-EPROWS（#413）把詳細頁改成整頁捲動。本區塊畫在集清單下面，跟著整頁捲動，不另做捲動區。

本任務不做：

- 「《系列名》選集」區塊（UX-DETAIL-COLLECTION）。本區塊在它的下面，見第 4 節。
- 加入清單的「+」（UX-MYLIST-NF）。不畫，不留空位。
- 鍵盤移到卡片（`Tab`、方向鍵）。本任務只有滑鼠點選。整頁捲動合併後另開任務。
- 「關於《片名》」區塊（REQ-UX-080）。

數值都在 `src/theme.rs` 的 `theme::similar`（REQ-STY-001）。單位是邏輯像素。

## 1. 版面

區塊寬度 `W` 是面板的內容寬（面板寬減左右各 32）。面板最寬 1000 時，`W` 是 936。

```
── 32 ──（區塊上方的間距 GAP_TOP）
類似影片（22px，白）                                  ← 標題列高 32
── 12 ──
┌ 卡片 ─────────────┐ 16 ┌ 卡片 ─────────────┐ 16 ┌ 卡片 ─────────────┐
│ 縮圖 16:9   [迷你影集]│    │ 縮圖     [2 小時 7 分鐘]│    │ …                 │
│                   │    │                   │    │                   │
├───────────────────┤    ├───────────────────┤    ├───────────────────┤
│ 12                │    │                   │    │                   │
│ [16+] [高畫質] 2024 │    │ [13+] 2023         │    │                   │
│ 8                 │    │                   │    │                   │
│ 簡介（14px，最多 4 行）│    │                   │    │                   │
│ 12                │    │                   │    │                   │
└───────────────────┘    └───────────────────┘    └───────────────────┘
── 16 ──
（第 2 列，第 3 列…）
```

### 1.1 格子

| 項目 | 值 |
|---|---|
| 欄數 | 3（`COLS`）。7 張卡片排成 3、3、1。最後 1 列靠左 |
| 卡片間距 | 左右與上下都是 16（`CARD_GAP`） |
| 卡片寬 | `(W - 2 × 16) / 3`。`W` 936 時是 301.3 |
| 卡片底色 | 灰 47（`CARD_BG`）。滑鼠停在卡片上：灰 64（`CARD_BG_HOVER`） |
| 卡片圓角 | 4（`RADIUS_CARD`） |

### 1.2 卡片的內容（由上往下）

| 元件 | 位置與尺寸 | 樣式 |
|---|---|---|
| 縮圖 | 卡片頂端，寬同卡片，高是寬 × 9 / 16 | 圖片蓋滿。沒有圖片時填灰 70（`STILL_BG`），中間寫片名（16px，白，1 行，太長截斷） |
| 右上角的文字 | 縮圖右上角，離上與右各 6（`CORNER_MARGIN`）。底框左右內距 6 | 13px（`FONT_CORNER`），白。底框黑，透明度 170/255，圓角 3。影集寫季數或集數文字（`numSeasonsLabel`，照原文）。電影寫長度，寫法照 REQ-UX-078（`browse_details::length_text`，例如「2 小時 7 分鐘」）。沒有資料時不畫底框 |
| 資訊列 | 縮圖下方 12（`INFO_PAD`），高 26（`FACT_ROW_H`），左右內距 12 | 分級的框、高畫質的框、年份，由左到右。用詳細頁資訊區同一個畫法（`browse_details::draw_facts`：框是 13px 字與灰 150 的 1 px 框，年份 16px 灰 190）。沒有的項目不畫，下一項往左移 |
| 簡介 | 資訊列下方 8（`SYN_GAP`） | 14px（`FONT_SYNOPSIS`），灰 210（`SYNOPSIS`），最多 4 行（`SYN_ROWS`），超過的截斷 |
| 下方內距 | 12（`CARD_PAD_BOTTOM`） | |

- 不畫片名的文字列（網頁版的卡片只有縮圖，片名在縮圖的圖裡）。沒有縮圖時，片名寫在縮圖的位置。
- 簡介固定留 4 行的高度（每行 20，`SYN_LINE_H`）。同一列的卡片一樣高，簡介較短的卡片下方留白。
- 「+」（加入清單）在 UX-MYLIST-NF 合併前不畫，資訊列右邊不留空位。

## 2. 區塊的高度（給 #413 的接點）

高度只由卡片數 `n` 與區塊寬 `W` 決定，不看文字內容。函式是 `browse_similar::section_height(n, W)`，純函式，有單元測試。

```
卡片寬  cw = (W - (COLS - 1) × CARD_GAP) / COLS
縮圖高  th = cw × 9 / 16
卡片高  ch = th + INFO_PAD + FACT_ROW_H + SYN_GAP + SYN_ROWS × SYN_LINE_H + CARD_PAD_BOTTOM
          = th + 12 + 26 + 8 + 80 + 12 = th + 138
列數    rows = ceil(n / COLS)
區塊高  n = 0 時是 0（不畫，不留空位）
        其他：GAP_TOP + HEADING_H + rows × ch + (rows - 1) × CARD_GAP
          = 32 + 44 + rows × ch + (rows - 1) × 16
```

`W` 936、`n` 7 時：`cw` 301.3，`th` 169.5，`ch` 307.5，區塊高 1030.5。

#413 的接點用法：

1. 整頁捲動的內容高度加上 `section_height(n, W)`。
2. 在集清單（或電影的預告區）下方的 `y` 呼叫 `browse_similar::draw_section(ui, clip, left, y, W, …)`。`clip` 是可以看到的範圍（面板內、捲動區內）。在 `clip` 外的卡片不接受點選。
3. 函式回傳點到的卡片序號。詳細頁呼叫 `Model::similar_open(i)`。

本任務先合併時（#413 還沒合併），接在現在的版面：

- 電影：在簡介（或預告區）下方。
- 影集：集清單的高度改成「集數 × 92」，最多到面板底，區塊接在集清單（與預告區）下方。
- 面板截掉面板外的部分，看不到（現在的版面沒有捲動）。#413 合併後由整頁捲動解決。

## 3. 狀態

| 狀態 | 畫面 | log |
|---|---|---|
| 詳細頁還在讀取 | 不送請求，不畫 | 無 |
| 讀取中（詳細頁已就緒） | 不畫，不留空位 | `page=details similars request id=<id>` |
| 有 n 張（n ≥ 1） | 標題與 n 張卡片，照回應的順序 | `page=details similars ready count=<n> ms=<毫秒>` |
| 0 張 | 不畫，不留空位 | `page=details similars ready count=0 ms=<毫秒>` |
| 失敗 | 不畫，不留空位。詳細頁其他部分照常 | `error page=details similars (<錯誤>)`。只印錯誤種類，不印片名 |
| 服務沒有這個資料（Disney+） | 不畫 | 同 0 張 |

- 請求只在詳細頁的讀取成功之後送 1 次（Netflix：在現有的詳細頁請求之後），在背景執行緒，不擋詳細頁。
- 直接播放（DEF-PLAY-OPENS-DETAIL）讀的詳細頁不顯示，不送這個請求。
- 縮圖：用回應中的圖片欄位。沒有時，用首頁或搜尋結果中同一部片已經有的卡片圖（同一張 16:9 的 boxart）。都沒有時，畫灰底與片名。
- `NFVIEW_UI_LAYOUT=1` 時，詳細頁的版面行加 1 段：`similar=<n>:<欄>x<列> card=<寬>x<高> top=<y> corners=<每張：kind、len 或 ->`。沒有區塊時是 `similar=-`。不印片名。

## 4. 區塊順序

照 REQ-UX-081，由上往下：

1. 集清單（影集）或簡介與預告區（電影）。
2. 「《系列名》選集」（UX-DETAIL-COLLECTION，還沒做，只有電影）。
3. 「類似影片」（本任務）。
4. 「關於《片名》」（REQ-UX-080，還沒做）。

## 5. 互動

| 動作 | 結果 |
|---|---|
| 滑鼠停在卡片上 | 卡片底色變灰 64，游標變手形 |
| 點卡片的任何位置（縮圖、資訊列、簡介） | 開那部片的詳細頁（REQ-UX-012，NF-OBS-1220 第 50 項 [不確定]，照現行規則）。原本的詳細頁留在頁面堆疊中。log：`page=details similar open index=<i> id=<id>`，接著 `page=details open id=<id> kind=<show|movie>` |
| 在新的詳細頁按 `Esc`、「關閉」或點暗色區 | 回到上一個詳細頁，保留它的季、集的焦點與類似影片。上一頁有還沒讀完的部分時，重新送那個請求 |
| 連續點下去 | 每次多 1 層。`Esc` 一次退 1 層，退完回到首頁或搜尋頁 |

## 6. 假資料

`tests/fixtures/browse/titles-ux-similar.json`（由 `gen-ux-similar.py` 產生）。片名都是虛構的。用搜尋「類似測試」找到。

| id | 種類 | 類似影片 |
|---|---|---|
| 89701 | 電影「類似測試電影」 | 7 部：89711～89717，影集與電影混合，有高畫質與沒有的 |
| 89702 | 影集「類似測試影集」（1 季 3 集） | 3 部：89711、89714、89712 |
| 89703 | 電影「類似測試無資料」 | 沒有（不畫區塊） |
| 89711～89717 | 類似影片的目標 | 89711 開詳細頁後有 2 部類似影片（89701、89702），用來測連續點與 `Esc` |

讓查詢失敗：`--fake-fail similars:0:60`（假目錄），或 `NFVIEW_INJECT_NET_ERR=0:60:catalog.netflix`（每個目錄讀取都失敗）。

## 7. Netflix 的請求與欄位

| 項目 | 值 | 依據 |
|---|---|---|
| `operationName` | `VideoDetailsModalSimilars` | NF-OBS-1220 第 49 項 |
| persisted query | `id` `a10fe1f8-67dd-433d-b9c5-71bcc06df2a1`，`version` 102 | 同上 |
| `variables.ids` | `[<這部片的 id>]`，數字 | 同上（鍵名）。值的型別照 Pinot 的 `videoId`（數字）**[不確定]** |
| `variables.isKids` | 目前設定檔是兒童設定檔時 `true`，否則 `false` | 設定檔清單的 `isKids`（`catalog.rs` 的 `profiles`）。沒有讀過清單時是 `false` **[不確定]** |
| `variables.enableEntityCapabilityStates` | `true` | 名稱是功能開關。紀錄只有鍵名 **[不確定]** |
| `variables.provideCanonicalEntityView` | `true` | 同上 **[不確定]** |
| `variables.artworkContext` | `{}` | 紀錄只有鍵名。空物件不宣告新的能力 **[不確定]** |
| `variables.opaqueImageFormat` | `"JPG"` | 現有的 Falcor 卡片圖用 `jpg` **[不確定]** |
| 標頭 | 和搜尋、`FetchMoreSections` 相同的網頁版 GraphQL 標頭，`operation-name` 改成本請求，`originating.url` 是 `/browse` | `catalog_pinot::headers` 的做法 |
| 回應 | `data.entities[]` | NF-OBS-1219 第 43 行 |
| id、種類 | `videoId`，`__typename`（`Show` 或 `Movie`，其他種類略過） | Pinot 的 entity |
| 片名 | `title` | **[不確定]** |
| 分級、高畫質、年份、季數文字 | `title_facts`（`contentAdvisory.certificationValue`、`playbackBadges[]`、`latestYear`、`numSeasonsLabel`） | REQ-UX-078，#412 |
| 電影長度 | `runtimeSec`，沒有時 `runtime`（秒） | **[不確定]** |
| 簡介 | `contextualSynopsis.text`，沒有時 `synopsis`（字串或 `.text`） | **[不確定]** |
| 縮圖 | 第 1 層鍵名含 `art` 或 `image` 的物件中的 `url`（鍵名照字母序找） | **[不確定]** |

- 診斷 log 1 行：`[catalog] similars n=<數目> keys=<第 1 個 entity 排序後的鍵>`。只有鍵名與數目，不印值與片名。qa 用租約實測時，用這行確認鍵名。
- 不快取。每次開詳細頁送 1 次。HTTP 401、404 時重新讀 `/browse` 再送 1 次（和搜尋相同）。
