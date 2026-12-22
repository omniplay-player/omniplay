# qa 觀察紀錄：詳細視窗的關閉鍵捲動與選集卡片（2026-12-22）

- **目的：** `wt/lead-build/qa-batch-1221.md` 第 6、7 項（lead 決定 145 第 4 點、補充 3）。給 REQ-STY-011 與 UX-DETAIL-CLOSE-SCROLL 用。
- **租約：** `RC-v0.7.0`（lead 發，到 21:39）。qa 在 21:05 歸還。
- **網頁版：** lead 開的測試瀏覽器（CDP `127.0.0.1:9336`，無頭）。先選第 2 個設定檔。用 `Page.navigate` 開 `/title/83162991`，詳細視窗直接開啟，不點海報。視窗 913x901。
- **記錄規則：** 只記類別名稱、座標、`position`、背景色、路徑名稱與數目。不記 cookie、token、URL 參數值。不截圖。`Runtime.evaluate` 只讀，第 6 項的點擊除外。
- **結束：** 9336 轉到 `about:blank`。

## 第 7 項：捲動時的關閉鍵

| 狀態 | 捲動量 | 關閉鍵（x, y, 寬, 高） | `position` | 詳細視窗 |
|---|---|---|---|---|
| s0 開啟時 | `scrollY=0` | 830, 68, 36, 20 | `static` | 1 個（`previewModal--container … detail-modal`） |
| s1 往下捲後 | `scrollY=2400` | 830, -2332, 36, 20 | `static` | 1 個 |

- 關閉鍵跟著內容捲走。y 從 68 變成 -2332，差 2400，和捲動量相同。它不固定在視窗右上。
- 關閉鍵的上層元素的 `position` 依序是 `static`、`absolute`、`static`、`absolute`。沒有 `fixed` 或 `sticky`。
- 捲動後，關閉鍵原本位置的元素不在可見範圍內（`visibleInViewport: false`）。
- 捲動後視窗頂端沒有不透明的帶狀區。頂端的 6 個元素都是卡片的元素（`titleCard--container`、`titleCard-imageWrapper`、`ptrack-content` 等），背景都是 `rgba(0, 0, 0, 0)`。
- 捲動的是整頁（`scrollY`），詳細視窗外層的捲動量是 0。首頁（`lolomo`）仍在底下。

## 第 6 項：點選集卡片的資訊區

- 腳本捲到選集區（`titleGroup--container`，卡片元素共 32 個），點第 1 張有簡介的卡片的資訊區（`.titleCard--metadataWrapper`）。點擊位置在圖片下方（`belowImage: true`），不是海報。
- 結果：網頁版沒有開第 2 層詳細視窗，直接轉到 `/watch/<id>`（s2：詳細視窗 0 個，關閉鍵 0 個，沒有首頁）。選集卡片的資訊區也會直接播放。
- 腳本偵測到 `/watch` 後停止，轉到 `about:blank`。停在播放頁 5 秒以內。
- 這段時間的播放請求：`/playapi/cadmium/manifest/1` 1 次、`pbo_tokens` 1 次、`/msl/playapi/cadmium/licensedmanifest/1` 3 次。沒有 `pbo_licenses` 的 release 請求。播放頁的片 id 沒有記錄。
- 處理：見 `wt/lead-build/qa-rc070-web-incident.md` 與 lead 的 `wt/lead-build/rc070-web-incident-lead.md`。之後不點選集卡片的任何位置，只讀 DOM。
- 「第 2 層詳細視窗底下顯示什麼」沒有結果。類似影片卡片沒有測。lead 決定下次只點類似影片卡片的展開鍵確認。

## 結論

| 項目 | 網頁版 |
|---|---|
| 捲動時的關閉鍵 | 跟著內容捲走（`position: static`），不固定 |
| 捲動後的頂端 | 沒有不透明的帶狀區，底色透明 |
| 選集卡片的資訊區 | 直接播放，不開第 2 層 |
| 第 2 層底下的畫面 | 未觀察 |
