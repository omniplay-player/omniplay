# 多服務 roadmap（台灣與美國 OTT）

使用者要求：把台灣與美國市面上的 OTT 服務列成 roadmap（2026-12-14）。本檔由 coordinator 起草，pm 維護排序，lead 拆任務。

## 1. 說明

- 本檔依據 2026 年中以前的公開資訊。服務名稱、上架地區、DRM 與解析度都可能改變。每個服務開發前，先做研究任務（比照 B0、D0）確認。
- 「Linux 最高解析度」是瀏覽器等級 Widevine（L3）通常拿到的上限。「?」表示還沒確認。
- 只接有正式授權的服務。非官方網站不列入（例如 3kor 這類韓劇站）。
- 界線沿用 Netflix：只走 CDM 的 `DecryptAndDecodeFrame`，不取出金鑰，介面不放服務的商標。
- 只在美國上架的服務，使用者人在台灣時無法使用。用 VPN 改變地區可能違反服務條款，本專案不支援。

## 2. 排序原則

使用者決定（coordinator 轉達，2026-12-14）：先用用戶數排名，前面的先做。

1. 用戶數的指標依序取第 1 個有公開數字的：付費訂閱數、月活躍用戶數（MAU）、其他數字。其他數字指註冊數、訪客數、家戶數。用「其他數字」排序的服務，在表中標示，排名可能偏高。
2. 台灣與美國分開公布時，用合計或全球數字。
3. 找不到數字的服務排在有數字的服務之後。它們之間，台灣可以使用的排前面，因為使用者可以實測。
4. 只在美國上架的服務，照用戶數排，表中標「美國限定」。使用者人在台灣無法使用。研究照順序做，開發任務等使用者能實測才派（`docs/multiservice/plan.md` 第 10 節）。
5. 例外：
   - Netflix、Disney+ 已經開始做，不受排序影響。
   - YouTube 排在所有服務的第 1 個，不依用戶數（使用者決定，coordinator 轉達，2026-12-14）。取代先前「YouTube 排最後」的決定。
6. 沒有加密的串流可以用 libav 解碼（lead 決定 54）。研究時要確認每種內容的加密狀態。有任何加密就只能走 CDM。服務插入的廣告（SSAI）照原樣播放。

## 3. 排序

數字由 pm 查詢公開資料（2026-12-14）。數字會過時，每次排下一個研究任務前，pm 重新確認前 3 名。

### 3.1 已經開始

| 服務 | 狀態 |
|---|---|
| Netflix | 播放已完成。選片畫面在 v0.3.0 |
| Disney+ | D0 研究、D1 播放，v0.4.0。同一版做 TD-MULTISRC、M1～M6、設定檔 P0～P2 |

### 3.2 依用戶數排序

| 順序 | 服務 | 用戶數 | 指標 | 時間點 | 來源 | 地區 | DRM（待研究確認） | 備註 |
|---|---|---|---|---|---|---|---|---|
| 1 | YouTube（一般影片、電影租借、Premium） | 不依用戶數 | — | — | — | 台灣、美國 | 一般影片沒有加密，租借影片用 Widevine | 使用者決定排第 1（2026-12-14），取代「排最後」。研究任務 R-youtube。參考：Music 加 Premium 付費 1.5 億以上（Alphabet，2026-10）。第 1 版用免費帳號，廣告照原樣播放（lead 決定 71（dff29be，2026-12-15），使用者沒有 Premium）。研究 R-youtube-free。R-youtube-free 結論：有條件可行，風險高（lead 決定 72（f440c68，2026-12-15））。開發任務等使用者實測 T1，廣告等 T5、T6 |
| 2 | Prime Video | 2 億以上 | 付費會員（Prime 整體，不只影音） | 2021-04 | Amazon 股東信（官方最後一次公布） | 台灣、美國 | Widevine | 另有廣告方案每月 3.15 億觀看人（Amazon，2025-11），不是訂閱數 |
| 3 | HBO Max | 1.40 億以上 | 付費訂閱 | 2026-03-31 | WBD Q1 2026 財報 https://www.sec.gov/Archives/edgar/data/0001437107/000143710726000055/a991wbd1q26earningsrelea.htm | 台灣、美國 | Widevine | |
| 4 | Viki | 1.27 億以上 | 其他：註冊使用者 | 2026-10-14 | Rakuten Viki 新聞稿 https://www.morningstar.com/news/pr-newswire/20261014sf71788/k-pop-sensation-le-sserafim-headlines-new-brand-campaign-for-asian-entertainment-streamer-rakuten-viki | 台灣、美國 | ? | 用註冊數排序，排名可能偏高 |
| 5 | Tubi | 1.1 億 | MAU | 2026-06-30 | The Desk https://thedesk.net/2026/08/tubi-user-count-july-2026/ | 美國限定 | 很多內容沒有加密 | 免費、有廣告 |
| 6 | Paramount+ | 8,220 萬 | 付費訂閱 | 2026-09-30 | Skydance Q3 2026，轉引 TheWrap https://www.thewrap.com/industry-news/business/paramount-earnings-q3-2026/ | 美國限定 | Widevine | 數字只經新聞轉引 |
| 7 | Pluto TV | 約 7,500 萬 | MAU | 2026 Q3 | Skydance 股東信，轉引 The Money Times https://themoneytimes.media/2026/11/11/pluto-tvs-monthly-active-users-decline-under-skydance-ownership/ | 美國限定 | ? | 以直播頻道為主。直播是另一套功能，要另做架構研究 |
| 8 | Hulu | 6,410 萬 | 付費訂閱 | 2025-09-27 | Disney FY25 Q4 財報 https://www.sec.gov/Archives/edgar/data/1744489/000174448925000154/fy2025_q4xprxex991.htm | 美國限定 | Widevine | Disney 之後不再公布。可能和 Disney+ 共用登入 |
| 9 | CATCHPLAY+ | 6,000 萬 | 其他：累計註冊會員 | 2026-05-21 | PChome 新聞 https://news.pchome.com.tw/entertainment/leho/20260522/index-77938980019201356006.html | 台灣 | ? | 約 9 成會員在台灣以外。用註冊數排序，排名可能偏高 |
| 10 | Peacock | 4,800 萬 | 付費訂閱 | 2026-09-30 | Comcast 10-Q https://www.sec.gov/Archives/edgar/data/0001166691/000162828026066863/cmcsa-20260930.htm | 美國限定 | Widevine | 含合作方案中還沒啟用的帳號 |
| 11 | Apple TV | 4,500 萬以上 | 付費訂閱 | 2025-10-14 | Apple 主管受訪，9to5Mac https://9to5mac.com/2025/10/14/eddy-cue-says-apple-tv-has-significantly-more-subscribers-than-analysts-estimate/ | 台灣、美國 | 網頁版 Widevine | 官方只說下限 |
| 12 | The Roku Channel | 2,900 萬戶 | 其他：28 天觸及家戶（估計） | 2026-10 | Samba TV https://samba.com/insights/fox-roku-will-reach-47-million-us-households-fifth-best-in-the-industry | 美國限定 | ? | 免費、有廣告 |
| 13 | Crunchyroll | 2,100 萬以上 | 付費訂閱 | 2026-03-31 | Sony 財報，轉引 Animehunch https://animehunch.com/crunchyroll-hits-21-million-subscribers-worldwide/ | 台灣、美國 | ? | 動畫 |
| 14 | Viu | 1,530 萬 | 付費訂閱 | 2026-06-30 | PCCW 1H 2026 新聞稿 https://www.pccw.com/assets/Common/files/press-release/2026/Jul/Press%20release_PCCW_1H%20results%202026_EN.pdf | 台灣 | ? | 和 2025 年底的數字對不上，可能是計算方式不同 |
| 15 | Starz | 1,270 萬 | 付費訂閱（串流） | 2025-12-31 | Starz Q4 2025 財報 https://www.sec.gov/Archives/edgar/data/929351/000092935126000009/q425ex991earningsrelease.htm | 美國限定 | ? | |
| 16 | AMC+ | 1,010 萬 | 付費訂閱（AMC 全部串流服務合計） | 2026-03-31 | The Desk https://thedesk.net/2026/05/amc-global-media-q1-2026-earnings-report/ | 美國限定 | ? | 不只 AMC+，排名可能偏高 |
| 17 | LiTV | 800 萬以上 | 其他：每月不重複訪客 | 約 2025 | 小丰子 3C https://tel3c.tw/blog/post/46589 | 台灣 | ? | 同一數字從 2017 年沿用，可能沒更新。有直播頻道 |
| 18 | LINE TV（含 KKTV） | 500 萬以上 | MAU | 2025-11-03 | 工商時報 https://www.ctee.com.tw/news/20251104700159-439901 | 台灣 | ? | KKTV 2026-01-01 起併入 LINE TV |
| 19 | BritBox | 400 萬以上 | 付費訂閱（國際版） | 約 2025 | BBC 總裁國會作證，轉引 IMDb News https://www.imdb.com/news/ni65161298/ | 美國限定 | ? | |
| 20 | GagaOOLala | 180 萬 | MAU | 2025-12 | Manila Bulletin https://mb.com.ph/2025/12/10/yearender-gagaoolala-founder-jay-lin-says-popularity-of-bl-gl-dramas-increased-in-2025 | 台灣 | ? | 註冊會員 500 萬以上 |
| 21 | 公視+ | 133 萬以上 | 其他：累計會員 | 2025-10-31 | 公視 114 年度營運成效 https://info-material.pts.org.tw/project/5G/5G_114_doc1.pdf | 台灣 | ? | |
| 22 | Hami Video | 約 100 萬 | 其他：用戶數（沒有說明是否付費） | 2026-01-15 | 經濟日報 https://money.udn.com/money/amp/story/5612/9267346 | 台灣 | ? | 可能要電信帳號 |
| 23 | friDay影音 | 找不到 | — | — | 只公布成長率（經濟日報 https://money.udn.com/money/story/11162/9605325） | 台灣 | ? | 遠傳 |
| 24 | MyVideo | 找不到 | — | — | 只公布成長率 | 台灣 | ? | 台灣大哥大 |
| 25 | 愛奇藝（台灣站） | 找不到 | — | — | 季報只有會員營收 https://ir.iqiyi.com/news-releases/news-release-details/iqiyi-announces-third-quarter-2026-financial-results | 台灣 | ? | |
| 26 | ESPN（直營串流） | 找不到 | — | — | Disney 不公布 | 美國限定 | Widevine | 直播運動為主 |
| 27 | MGM+ | 找不到 | — | — | Amazon 不分開公布 | 美國限定 | ? | |
| 28 | KOCOWA | 找不到 | — | — | 只有 2020 年的舊數字 | 美國限定 | ? | |

### 3.3 聚合服務

一個帳號看多家內容的服務分 2 類：

| 類型 | 例子 | 對本專案的意義 |
|---|---|---|
| 頻道訂閱與套餐 | Prime Video Channels、Apple TV Channels、The Roku Channel 的付費頻道；Hami Video、MyVideo、friDay影音 | 接上平台本身，就能播加購的頻道。播放走平台的 license。順序跟著平台本身 |
| 片源查詢（不播放，只查哪裡能看） | JustWatch（MAU 5,000 萬以上，2026-09，PPC Land https://ppc.land/streaming-guide-justwatch-to-run-its-own-service-in-12-markets/）、Reelgood（MAU 400 萬以上，2020-05，Forbes） | M2 合併搜尋之後才做。先確認 API 授權條款。研究項目由 lead 另寫。JustWatch 排在 Reelgood 前面 |

### 3.4 不列入

| 類型 | 例子 | 原因 |
|---|---|---|
| 直播電視套餐 | YouTube TV、Sling TV、Fubo、Philo | 直播頻道與節目表是另一套功能，且只在美國 |
| 需要第三方帳號 | 有線電視業者登入的頻道 App | 要電信或有線電視帳號 |
| 非官方網站 | 3kor 這類網站 | 沒有正式授權 |

## 4. 每個服務的共用步驟

1. 研究任務 `R-<服務 id>`，範本是 D0（`docs/multiservice/plan.md` 第 10 節）。查下列項目：
   - 登入與 token、license 請求。
   - 播放清單格式（DASH 或 HLS）與加密模式（`cenc` 或 `cbcs`）。每種內容的加密狀態與判斷方式（lead 決定 54）。
   - 最高解析度、目錄 API、設定檔 API。
2. 研究結果可行時，拆成播放、目錄、設定檔 3 個任務，接上多來源架構。
3. 實測需要使用者的帳號。使用者在 herdr pane 自己登入，帳號資訊不經過對話。

## 5. pm 決定（2026-12-14）

- lead 依 3.2 節的順序派研究任務，一次最多 1 個。v0.3.0、v0.4.0 的任務優先。
- 研究結論是不可行時，在 3.2 節該服務的備註寫「不可行」與原因，順序移到最後。
- 美國限定的服務：研究照順序做。開發任務等使用者能實測才派。不能實測的驗收項目判 Redo。
- 直播功能（Pluto TV 的頻道、LiTV 的頻道）要另做架構研究。同一服務的隨選內容可以先做。
- 第 1 個用到 libav 解碼（沒有加密的內容）的服務，它的開發任務是 REQ-CLR-001～007 的里程碑。依新順序暫定改成 YouTube 的一般影片（原本暫定 Tubi）。R-youtube 確認一般影片沒有加密（lead 決定 68）。里程碑暫時維持 YouTube（lead 決定 71（dff29be，2026-12-15））。R-youtube-free 判定不可行時，里程碑改回 Tubi，pm 通知 sa。
