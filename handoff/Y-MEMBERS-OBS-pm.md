# Y-MEMBERS-OBS：YouTube 會員專屬影片的網頁版觀察（pm → qa，2026-12-28）

來源：使用者的功能需求（唯讀分頁轉交，決定 261）。queue-local 第 274 列。之後 sa 依這份觀察寫 REQ（第 275 列 Y-MEMBERS-ONLY）。

## 要記的事
1. 網頁版怎麼標會員專屬影片：卡片上的徽章文字、回應中的欄位（renderer 名稱、badge 的 style 或 label）。記欄位名稱與所在的 renderer，不記帳號資料。
2. 每個頁面各看 1 次：首頁、訂閱、搜尋、觀看頁的推薦清單、頻道頁（含「會員」分頁，如果有）、播放清單。
3. 比較 3 種狀態：未登入、已登入但不是這個頻道的會員、已是會員（沒有會員帳號就寫「未觀察」）。
4. 現有 omniplay（v0.24.0）的 InnerTube 回應裡，同一部片有沒有同樣的標示。
5. 點會員專屬影片時，網頁版顯示什麼。

## 限制
- 已登入的觀察用登入的測試瀏覽器。TD-CRED-BROWSER 合併前向 lead 申請，合併後用 `tools/cred_browser.py`（決定 261）。
- 只讀頁面本來就會收到的回應，不為判斷另送請求。
- 不讀、不印 cookie 與 token。
- 寫 `docs/qa/Y-MEMBERS-OBS.md`，做完通知 pm 與 sa。
