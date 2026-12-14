# 多服務 roadmap（台灣與美國 OTT）

使用者要求：把台灣與美國市面上的 OTT 服務列成 roadmap（2026-12-14）。本檔由 coordinator 起草，pm 維護排序，lead 拆任務。

## 1. 說明

- 本檔依據 2026 年中以前的公開資訊。服務名稱、上架地區、DRM 與解析度都可能改變。每個服務開發前，先做研究任務（比照 B0、D0）確認。
- 「Linux 最高解析度」是瀏覽器等級 Widevine（L3）通常拿到的上限。「?」表示還沒確認。
- 只接有正式授權的服務。非官方網站不列入（例如 3kor 這類韓劇站）。
- 界線沿用 Netflix：只走 CDM 的 `DecryptAndDecodeFrame`，不取出金鑰，介面不放服務的商標。
- 只在美國上架的服務，使用者人在台灣時無法使用。用 VPN 改變地區可能違反服務條款，本專案不支援。

## 2. 排序原則

1. 使用者有訂閱的服務優先。
2. 有網頁版且用 Widevine 的服務優先。網頁版能在 Linux 的 Chrome 播放，代表 CDM 這條路走得通。
3. 能接上多來源架構（TD-MULTISRC、M1～M6）與設定檔選單（P0～P2）的服務優先。
4. 直播、需要第三方帳號（電信、有線電視）的服務排最後。

## 3. 階段

### 階段 0：Netflix（進行中，v0.2.0～v0.3.0）

| 服務 | 地區 | 狀態 |
|---|---|---|
| Netflix | 台灣、美國 | 播放已完成。選片畫面在 v0.3.0 |

### 階段 1：多來源架構與 Disney+（v0.4.0）

| 服務 | 地區 | DRM | Linux 最高解析度 | 備註 |
|---|---|---|---|---|
| Disney+ | 台灣、美國 | Widevine | 720p（?） | D0 研究。HLS 與 `cbcs` 要確認 |

同一階段做 TD-MULTISRC、M1～M6、設定檔選單 P0～P2。

### 階段 2：國際大型服務（台灣、美國都有）

| 服務 | 地區 | DRM | Linux 最高解析度 | 備註 |
|---|---|---|---|---|
| Prime Video | 台灣、美國 | Widevine | ?（瀏覽器常見 480p～720p） | |
| HBO Max | 台灣、美國 | Widevine | 720p（?） | 美國曾改名 Max，2025 年改回 HBO Max |
| Apple TV（原 Apple TV+） | 台灣、美國 | 網頁版 Widevine | ? | 蘋果裝置用 FairPlay，本專案只看網頁版 |
| YouTube（電影租借與 Premium） | 台灣、美國 | 一般影片無 DRM，租借影片用 Widevine | 一般影片 4K | 一般影片不需要 CDM。租借影片走 CDM |

### 階段 3：台灣在地服務

| 服務 | DRM | Linux 最高解析度 | 備註 |
|---|---|---|---|
| CATCHPLAY+ | Widevine（?） | ? | 電影為主 |
| KKTV | Widevine（?） | ? | 日劇、韓劇、動畫 |
| friDay影音 | Widevine（?） | ? | 遠傳 |
| LINE TV | ? | ? | 有免費廣告內容 |
| MyVideo | Widevine（?） | ? | 台灣大哥大 |
| Hami Video | ? | ? | 中華電信，可能要電信帳號 |
| LiTV | ? | ? | 有直播頻道 |
| 愛奇藝（台灣站） | Widevine（?） | ? | 陸劇 |
| Viu | Widevine（?） | ? | 韓劇 |
| 公視+ | ? | ? | 公共電視 |
| GagaOOLala | ? | ? | 同志影音 |

### 階段 4：美國主要服務（只在美國上架）

| 服務 | DRM | Linux 最高解析度 | 備註 |
|---|---|---|---|
| Hulu | Widevine | 720p（?） | 美國 Disney+ 方案可綁 Hulu。可能和 Disney+ 共用登入 |
| Peacock | Widevine | 720p（?） | NBCUniversal |
| Paramount+ | Widevine | 720p（?） | |
| ESPN（直營串流） | Widevine | ? | 直播運動為主 |
| Starz | Widevine（?） | ? | |
| MGM+ | Widevine（?） | ? | |
| AMC+ | Widevine（?） | ? | |
| BritBox | Widevine（?） | ? | 英國節目 |

### 階段 5：題材型與跨區服務

| 服務 | 地區 | 備註 |
|---|---|---|
| Crunchyroll | 台灣、美國 | 動畫 |
| Viki | 台灣、美國 | 韓劇、陸劇，有免費廣告內容 |
| KOCOWA | 美國 | 韓國電視台節目 |

### 階段 6：免費廣告服務（FAST，美國為主）

| 服務 | 備註 |
|---|---|
| Tubi | 很多內容沒有 DRM。廣告由伺服器插入（SSAI），要另外處理 |
| Pluto TV | 以直播頻道為主 |
| The Roku Channel | 網頁版可看 |

### 聚合服務

一個帳號看多家內容的服務，分 2 類：

| 類型 | 例子 | 地區 | 對本專案的意義 |
|---|---|---|---|
| 頻道訂閱（在平台內加購別家頻道） | Prime Video Channels、Apple TV Channels、YouTube Primetime Channels、The Roku Channel 的付費頻道 | 美國為主 | 接上平台本身，就能播加購的頻道。播放走平台的 license |
| 電信與套餐平台 | Hami Video、MyVideo、friDay影音（有加購頻道與套餐） | 台灣 | 同上。可能要電信帳號 |
| 片源查詢（不播放，只查哪裡能看） | JustWatch、Reelgood | 台灣、美國 | 合併選片畫面可以用它查「這部片在哪個服務」，再交給對應服務播放。要確認 API 授權條款 |

片源查詢適合放在多來源架構之後（M2 合併搜尋之後），讓搜尋結果列出使用者已訂閱服務中的片源。

### 不列入或最後再評估

| 類型 | 例子 | 原因 |
|---|---|---|
| 直播電視套餐 | YouTube TV、Sling TV、Fubo、Philo | 直播頻道與節目表是另一套功能，且只在美國 |
| 需要第三方帳號 | 有線電視業者登入的頻道 App | 要電信或有線電視帳號 |
| 非官方網站 | 3kor 這類網站 | 沒有正式授權 |

## 4. 每個服務的共用步驟

1. 研究任務。查下列項目：
   - 登入與 token、license 請求。
   - 播放清單格式（DASH 或 HLS）與加密模式（`cenc` 或 `cbcs`）。
   - 最高解析度、目錄 API、設定檔 API。
2. 研究結果可行時，拆成播放、目錄、設定檔 3 個任務，接上多來源架構。
3. 實測需要使用者的帳號。使用者在 herdr pane 自己登入，帳號資訊不經過對話。

## 5. 待使用者決定

- 使用者目前訂閱哪些服務？這決定階段 2 以後的順序。
