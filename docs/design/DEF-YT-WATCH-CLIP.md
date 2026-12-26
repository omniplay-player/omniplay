# DEF-YT-WATCH-CLIP：觀看頁的章節重複

issue #974。版面的基礎是 `docs/design/Y-UI-WATCH.md`。這份文件寫章節重複的根因與修法，以及左邊切字的調查結果。改成網頁版的版面是另一個任務。

## 1. 章節清單出現 2 次

### 根因

根因在資料層，`src/youtube_catalog.rs` 的 `chapters_of`。

`next` 回應有 2 組相同的 `macroMarkersListItemRenderer`：

| 位置 | 內容 |
|---|---|
| `engagementPanels[]` 的 `macroMarkersListRenderer.contents` | 章節面板 |
| `engagementPanels[]` 的 `structuredDescriptionContentRenderer.items[].horizontalCardListRenderer.cards` | 說明面板的章節卡片 |

舊的程式收集整個回應的 `macroMarkersListItemRenderer`。回報的影片有 7 個章節，程式得到 14 個。這個數字來自 2026-12-26 沒有登入的 `next` 回應。

多出來的反白列有相同的根因。目前章節是「開始時間小於等於播放位置的最後 1 項」。位置是 0 時，第 1 組與第 2 組的第 1 項都符合，程式選第 2 組的第 1 項。

### 修法

- 只讀第 1 個有項目的 `macroMarkersListRenderer`。
- 回應沒有這個清單時，讀整個回應的 `macroMarkersListItemRenderer`。開始時間與標題都相同的項目只留第 1 個。
- 沒有 `macroMarkersListItemRenderer` 時，照舊讀 `chapterRenderer`。

lead 已同意這張單改 `chapters_of` 與它的測試（issue #974 的留言）。

## 2. 左邊的字：不是缺陷

回報寫「返回」、標題與頻道名的第 1 個字看不到。這不是程式的缺陷，這張單不改內距。

- 使用者的截圖是選取的區域（1366×968），不是整個視窗（寬 1920）。截圖的左邊界在視窗內約 27 px，推薦欄在截圖範圍外（lead 在 issue #974 的留言）。
- 觀看頁的左右內距是 32（`theme::youtube::PAD`）。下列情形的字都完整：700×720、1280×720、1900×1000、1920×1080 全螢幕、最大化，以及播放後返回。
- 視窗寬 1280 時，上方列的內距是 48，觀看頁是 32。內距一致的問題由觀看頁照網頁版改版的任務處理。

## 3. 測試

`chapters_in_two_panels_are_listed_once`（`src/youtube_catalog.rs`）檢查 3 種情形，結果都是 7 項：

- 章節面板在前，說明面板在後。
- 說明面板在前，章節面板在後。
- 沒有章節面板，說明面板的項目重複。

## 4. 截圖

截圖用 `tools/headless.sh` 與假資料（`browse --fake`），視窗是 1280×720。假資料用回報的影片的標題、頻道名、說明與章節。假資料不經過 `chapters_of`，所以修改前放 14 個章節，修改後放 7 個。這 2 個數字是 `chapters_of` 修改前後讀真實回應的結果。

| 檔案 | 內容 |
|---|---|
| `DEF-YT-WATCH-CLIP/chapters-before-after.png` | 章節清單。左邊是修改前，右邊是修改後 |
