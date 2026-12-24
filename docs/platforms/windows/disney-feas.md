# Disney+ 在 Windows 路徑 B 的可行性（X1-WIN-DSN-FEAS）

來源：issue #627，lead 決定 189 第 7 點。範圍：只做可行性，不改程式。

- 電腦名稱、Windows 組建號碼、顯示卡（決定 149）：第 1 步不適用（沒有用到 Windows 電腦）。
- 日期：2026-12-24。

## 1. 第 1 步：公開 SDK 設定（實測）

### 1.1 做法

- 讀 Disney+ 網頁版用戶端公開的 SDK 設定。網址組法與 `src/disney_auth.rs` 的 `config_url` 相同：`https://client-sdk-configs.bamgrid.com/bam-sdk/v7.0/<client id>/browser/v36.0/linux/chrome/prod.json`。
- client id 是 Linux 版現在用的網頁用戶端 id（`disney-svod-3d9324fc`），platform 是 `browser`、`linux`、`chrome`。
- 只發一個沒有帳號的 GET。不送 license 請求。不讀登入資料。文件不含 token 與 API key 的值。
- 結果：HTTP 200，JSON，頂層鍵為 `application`、`commonHeaders`、`commonValues`、`logger`、`services`。

### 1.2 `services.drm.client.endpoints` 的 license 端點

`baseUrl` 是 `https://disney.playback.edge.bamgrid.com`。下表的路徑接在它後面。所有請求帶 `Authorization: Bearer {accessToken}`（佔位符，不是值）。

| 端點名稱 | 方法與路徑 | Content-Type | challenge 格式 |
|---|---|---|---|
| `playReadyLicense` | POST `/playready/v1/obtain-license.asmx` | `text/xml; charset=utf-8` | SOAP XML（PlayReady `AcquireLicense`，標頭 `SOAPAction: http://schemas.microsoft.com/DRM/2007/03/protocols/AcquireLicense`） |
| `playReadyLinearLicense` | POST `/playready/v1/channel/obtain-license.asmx` | 同上 | 同上（直播頻道） |
| `playReadyCapability` | POST `/playready/v1/capability.asmx` | 同上 | SOAP XML（同一組 `SOAPAction`） |
| `widevineLicense` | POST `/widevine/v1/obtain-license` | `application/octet-stream` | Widevine 二進位 challenge |
| `widevineLinearLicense` | POST `/widevine/v1/channel/obtain-license` | `application/octet-stream` | 同上 |
| `widevineCapability` | POST `/widevine/v1/capability` | `application/octet-stream` | 二進位 |
| `widevineCertificate` | GET `playback-certs.bamgrid.com/static/v1.0/widevine.bin` | 無 | 無 |
| `fairPlayLicense`、`fairPlayLinearLicense` | POST `/fairplay/v1/obtain-license`、`/fairplay/v1/channel/obtain-license` | `application/octet-stream` | FairPlay 二進位 |
| `fairPlayCapability` | POST `/fairplay/v1/capability` | `application/octet-stream` | 二進位 |
| `fairPlayCertificate` | GET `playback-certs.bamgrid.com/static/v1.0/disney/fairplay.cer` | 無 | 無 |
| `nagraLicense`、`nagraLinearLicense` | POST `/nagra/v1/obtain-license`、`/nagra/v1/channel/obtain-license` | `application/json` | JSON |
| `nagraCertificate` | GET `playback-certs.bamgrid.com/static/v1.0/disney/nagra.json` | 無 | 無 |
| `offlineFairPlay*`、`offlineWidevine*` | 離線 license 的取得、檢查、釋放、更新 | 各異 | 不在本任務範圍 |
| `silkKey` | GET，`href` 為空字串 | 無 | 無 |

PlayReady 的 `Accept` 是 `application/xml, application/vnd.media-service+json; version=2`。

`services.drm.client.extras.licenseEndpoints` 把 DRM 名稱對到端點：

| DRM 名稱 | vod／event | linear |
|---|---|---|
| `PLAYREADY` | `playReadyLicense` | `playReadyLinearLicense` |
| `WIDEVINE` | `widevineLicense` | `widevineLinearLicense` |
| `FAIRPLAY` | `fairPlayLicense` | `fairPlayLinearLicense` |
| `NAGRA`、`PRMNAGRA` | `nagraLicense` | `nagraLinearLicense` |

### 1.3 與裝置或作業系統有關的欄位名稱

- `commonValues.platformId`：值為 `browser`。
- `commonHeaders.X-BAMSDK-Platform`：值為佔位符 `{SDKPlatform}`，由用戶端填入（Linux 版填 `javascript/linux/chrome`）。
- 其他共用標頭名稱：`X-BAMSDK-Client-ID`、`X-BAMSDK-Version`、`X-Application-Version`、`X-DSS-Edge-Accept`、`X-Request-Yp-Id`。
- `services.media.client.endpoints.mediaPayload`：POST `/v7/playback/{scenario}`，標頭帶 `X-DSS-Feature-Filtering`。播放請求內文才帶 DRM 種類、解析度上限等能力欄位。設定檔沒有這些欄位的值，要看第 2 步的網頁觀察。
- `services.federatedGraph...query.optionalHeaders.X-Disney-Identity-Device-Token`：選用標頭名稱，與 DRM 無關。
- 設定中沒有 key system 字串、robustness 或 HDCP 等級的欄位。

### 1.4 附帶觀察

同一個 client id 的 `browser/v36.0/windows/edge`、`windows/chrome`、`windows/firefox` 設定檔也回 HTTP 200。只比對 `windows/edge` 與 Linux 版：`drm` 端點名稱清單相同，整份 JSON 有差異（差異內容未逐項記錄）。本任務不使用 Windows 平台的設定檔，Linux 版的身分規則（決定 56）不變。

## 2. 結論

- 有 PlayReady 端點：`playReadyLicense`、`playReadyLinearLicense`、`playReadyCapability`。challenge 是 SOAP XML，與 Media Foundation PlayReady 的 `AcquireLicense` 格式一致。
- **[推論]** 設定檔列出 PlayReady 端點，只證明服務在用戶端設定中有這條路。它不證明 Windows 網頁用戶端實際用 PlayReady，也不證明服務對本專案的路徑 B 發 license。後者要看第 2 步（Edge 網頁觀察 T1-D）：key system 是 `com.microsoft.playready.recommendation` 或 `com.widevine.alpha`。
- **[推論]** 「路徑 B 不可行」的條件（沒有 PlayReady 端點）不成立。第 1 步不判定「可行」，只判定「沒有被排除」。
- 本機部分到此結束。第 2 步由 win-lead 在這份文件補第 2 節，另開 PR。第 3 步要 sa 先寫 REQ、lead 核准後另開。
- 沒有取出或印出內容金鑰，沒有送 license 請求，沒有讀登入資料。

## 3. 第 2 步：網頁版觀察 T1-D

尚未執行。由 win-lead 在 home 補寫。需要 Disney+ 租約（lead 發，`docs/process/autoflow.md` 第 6.2 節），排在 17:00～22:00 以外。
