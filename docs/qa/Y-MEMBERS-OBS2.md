# qa：Y-MEMBERS-OBS2（已登入頻道首頁分頁的會員區塊）

- 日期：2026-12-28
- 來源：queue-local 第 282 列，Y-MEMBERS-ONLY 報告第 4 節。
- 環境：
  - 用 `tools/cred_browser.py` 開 9337（YouTube 已登入，無頭），用完已 `close 9337`。
  - 帳號不是這個頻道的會員。介面語言是英文。
- 頻道：`Drblz9QAZYY` 的頻道（`docs/qa/Y-MEMBERS-OBS.md` 的片）。
- 方式：
  - 整頁載入頻道的「首頁」與「影片」分頁，只讀頁面的 `ytInitialData`，沒有另送請求，沒有播放。
  - 卡片轉成「欄位路徑 = 值」再比較。值只留全大寫的列舉字、數字的型別、id 的前 4～6 個字元。
- 沒有記 cookie、token、已訂閱頻道的名稱。

## 1. 首頁分頁的區塊

`sectionListRenderer.contents[].itemSectionRenderer.contents[0]` 有 7 個區塊：

| 順序 | renderer | 卡片 | `endpoint.browseEndpoint.browseId` 的開頭 | `webPageType` |
|---|---|---|---|---|
| 0 | `recognitionShelfRenderer`（Our members） | 0 | — | — |
| 1 | `shelfRenderer` | 24 | 沒有 endpoint | — |
| 2 | `shelfRenderer`（Members-only videos） | 12 | `VLUUMO` | `WEB_PAGE_TYPE_PLAYLIST` |
| 3 | `shelfRenderer` | 12 | `UCJAPs`（頻道，帶 `params`） | `WEB_PAGE_TYPE_CHANNEL` |
| 4 | `reelShelfRenderer`（Shorts） | — | — | — |
| 5 | `shelfRenderer` | 12 | `UCJAPs`（帶 `params`） | `WEB_PAGE_TYPE_CHANNEL` |
| 6 | `shelfRenderer` | 12 | `UCJAPs`（帶 `params`） | `WEB_PAGE_TYPE_CHANNEL` |

- 卡片都是 `shelfRenderer.content.horizontalListRenderer.items[].lockupViewModel`。
- 會員區塊有 `playAllButton`，其他 `shelfRenderer` 的 endpoint 指向頻道的分頁。

## 2. 結構標記（不靠文字）

| 標記 | 位置 | 會員區塊 | 其他區塊 |
|---|---|---|---|
| A. 區塊的連結是會員專屬影片清單 | `shelfRenderer.endpoint.browseEndpoint.browseId` 以 `VLUUMO` 開頭，`webPageType` 是 `WEB_PAGE_TYPE_PLAYLIST` | 有 | 沒有 |
| B. 卡片的徽章 | `lockupViewModel.metadata.lockupMetadataViewModel.metadata.contentMetadataViewModel.metadataRows[].badges[].badgeViewModel` | `badgeStyle=BADGE_COMMERCE`，`iconName=PRICE_TAG`，12 張都有 | 沒有徽章 |

- 會員區塊卡片的 `badgeText` 是「Try for NT$0」（免費試用的優惠文字），不是「Members only」。
- `VLUUMO` 是 `VL` 加上會員專屬影片清單的 id（`UUMO` 加頻道 id 去掉 `UC` 的部分，Y-MEMBERS-OBS 第 2 節）。

## 3. 同 1 部片在 2 個分頁的差別

首頁分頁會員區塊的前 3 張，和「影片」分頁（30 張）的同 1 部片比較。3 部的結果相同：

| 欄位 | 首頁分頁的會員區塊 | 影片分頁 |
|---|---|---|
| `…badges[].badgeViewModel.badgeStyle` | `BADGE_COMMERCE` | `BADGE_MEMBERS_ONLY` |
| `…badges[].badgeViewModel.iconName` | `PRICE_TAG` | `SPONSORSHIP_STAR` |
| 只有首頁分頁才有的欄位 | 12～14 個：頻道頭像（`decoratedAvatarViewModel`）、選單、縮圖上的按鈕 | — |
| 只有影片分頁才有的欄位 | — | 沒有 |

- 首頁分頁多的欄位和會員無關，是首頁的卡片樣式。

## 4. 給 pm 與 lead 的判斷材料

- 標記 A 最直接：會員區塊的 endpoint 是會員專屬影片清單（`VLUUMO`），區塊內的卡片都是會員專屬。
- 標記 B 的 `BADGE_COMMERCE` 也出現在會員區塊的全部 12 張。**[推論]** 它的意思是「要付費才能看」。它也可能用在其他付費內容，例如付費電影。這次只看到這 1 個頻道，沒有看其他種類的付費內容。
- 2 個標記都不靠文字。
- 沒有觀察：未登入與已是會員的情況、其他頻道、中文介面。
