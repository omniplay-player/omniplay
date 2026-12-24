# UX-CARD-ART：卡片圖照網頁版，Netflix 不另疊片名圖

需求：REQ-UX-063、REQ-UX-064（`docs/requirements/ux-flow.md`）。issue #552。lead 決定 176 第 4 點。觀察記錄：`docs/qa/NF-OBS-BATCH1.md` 第 73 項。

本任務只改卡片上的片名。卡片的形狀（16:9、排末露出下一張）已經在 UX-CARD 做完，不變。主打區不變，Netflix 照現有的 `LOGO_UNBRANDED_STACKED`。

## 1. 卡片上的片名

每張首頁的卡片，片名只有 3 種狀態，由 `browse_home::card_title(service, 有圖, 有片名圖)` 決定：

| 服務 | 有 16:9 圖 | 有片名圖 | 卡片上的片名 |
|---|---|---|---|
| Netflix | 是 | 不看 | 沒有。圖上已有片名字樣 |
| Netflix | 否 | 不看 | 文字片名，在灰底的下緣 |
| 其他服務 | 是或否 | 是 | 片名圖，疊在圖的下方 |
| 其他服務 | 是或否 | 否 | 文字片名，在下緣的半透明帶上 |

- 卡片下方（圖的外面）沒有片名文字。文字片名只在圖內的下緣，而且只在沒有片名圖時畫。
- 同一張卡片不會同時有片名圖與文字片名。
- 片名圖還在下載時，卡片暫時沒有片名，不先畫文字，免得出現又消失。

## 2. 片名圖的位置（`browse_home::logo_rect`）

| 項目 | 值 |
|---|---|
| 最大寬 | 卡片寬的 60%（`LOGO_W`） |
| 最大高 | 卡片高的 30%（`LOGO_H`） |
| 左邊距、下邊距 | 卡片高的 6%（`LOGO_PAD`） |
| 比例 | 照圖的寬高比，不裁切、不遮蓋 |
| 有進度列 | 片名圖的下緣在進度列上緣上方，間距為邊距的一半 |

單位是邏輯像素，卡片大小照 REQ-STY-003。片名圖是服務給的內容圖片，不算服務的標誌（lead 決定 94）。介面不畫標誌、不加角標、不用品牌配色。

## 3. 圖的來源

### 3.1 Netflix

首頁請求（`FetchMoreSections`）的卡片圖參數，和網頁版相同，不改：

- `imageParamsForStandardBoxart`：`SDP`，342×192。
- `imageParamsForStandardBoxartHighRes`：`SDP`，665×375。
- `features`：`{"enableLockBadgeChecks":true,"fallbackStrategy":"STILL"}`。

Netflix 的角標與片名字樣在圖片本身，沒有獨立的欄位，所以沒有「選沒有角標的版本」的程式（REQ-UX-064）。`TitleRef.logo` 對 Netflix 永遠是 None。

### 3.2 其他服務

`TitleRef.logo` 放這部片的片名圖。服務給同一個片名圖的 2 個版本時，`catalog::pick_unbadged` 選沒有角標的版本。只有有角標的版本時，照原樣用它，不裁切、不遮蓋、不修改。

目前 Disney+ 的真實資料還沒有片名圖欄位的觀察記錄，`logo` 是 None，卡片顯示文字片名 **[不確定]**。取得觀察記錄後，只要在 `disney_catalog::title_ref` 填 `logo`，卡片不用再改。假資料用 `title_logo`（沒有角標）與 `title_logo_badged`（有角標）2 個欄位。

## 4. 記錄

`NFVIEW_UI_LAYOUT=1` 時，首頁的卡片片名數量改變就印 1 行：

```
[ui] layout card-title none=<沒有片名的卡片數> logo=<片名圖數> text=<文字片名數>
```

只算完全在畫面內的卡片。

## 5. 假資料

`tests/fixtures/browse/gen-ux-card-art.py` 產生 `logos/l2.png`（有角標的版本，右上角有白色方塊，是虛構的標記），並在標題檔加欄位：

| 標題 | 欄位 | 卡片 |
|---|---|---|
| Disney+ `…0001` | `title_logo` | 片名圖 |
| Disney+ `…0002` | `title_logo` 與 `title_logo_badged` | 沒有角標的版本 |
| Disney+ `…0003` | 只有 `title_logo_badged` | 有角標的版本，照原樣 |
| Disney+ `…0004` | 無 | 文字片名 |
| Netflix `81000` | `title_logo` | 沒有片名（Netflix 不看這個欄位） |

## 6. 驗收對照

| 驗收 | 做法 |
|---|---|
| REQ-UX-063 寬高比、露出 | 既有 `[ui] layout home` 的 `ratio`、`peek`，不退步 |
| Netflix 沒有片名圖 | `card-title none=` 計入 Netflix 卡片；`card_title_rules` |
| 其他服務片名圖在下方 | 截圖；`logo_rect_in_card` |
| 沒有片名圖顯示文字 | 截圖的 `…0004`；`card_title_rules` |
| REQ-UX-064 2 種情況 | `card_logo_versions`、`pick_unbadged_versions` |
| 請求參數和網頁版相同 | `catalog_pinot::tests::card_picture_params_are_the_web_ui` |
