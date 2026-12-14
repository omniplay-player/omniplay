# 多服務（Disney+ 與合併選片畫面）技術規畫

- 來源：使用者需求（coordinator 轉達，2026-12-14）。補充：選擇與切換一律在 GUI 用選單完成，不只靠命令列參數或環境變數。Disney+ 登入後同樣要先選設定檔，選單多服務共用。
- 排程：v0.3.0 之後。不影響 v0.3.0 的進度。
- 本文件是 lead 的技術規畫。需求與驗收條件由 sa 寫在 `docs/requirements/`，任務排序由 pm 決定。

## 1. 現況

| 項目 | 現況 | 對多服務的影響 |
|---|---|---|
| 目錄介面 | `src/browse.rs:86` 的 `Source` trait（`home`、`row_op`、`details`、`seasons`、`episodes`、`search`、`continue_watching`、`after_play`）。`Catalog` 是唯一的實作。 | 可以沿用。每個服務 1 個實作。 |
| 片名 id | `TitleRef.id` 等都是 `u64`（Netflix 的數字 id）。browse 的狀態、快取鍵、播放請求都用 `u64`。 | Disney+ 的 id 是字串。這是最大的耦合點。 |
| 播放 | browse 選片後直接走 Netflix 的 MSL、license 與 `engine`。 | 要依服務分派。 |
| 租約 | `tools/nflease.py` 只算 Netflix 的 1 個名額。 | 要分服務計算。 |
| 登入 | `nfplay login`，資料在 `~/.config/nfplay/`。 | 每個服務各自的登入狀態。 |

## 2. 任務拆分

| 任務 | 內容 | 依賴 | 可以開始的時間 |
|---|---|---|---|
| D0 | Disney+ 研究，寫 `docs/disney/research.md`（比照 B0，見第 3 節）。 | 無 | 下一個空出的 swe 名額 |
| TD-MULTISRC | 多來源目錄的結構（見第 4 節）。只改結構，行為不變。這是「預留結構」的任務。 | DEF-SUB-BG、DEF-RELEASE-LOG 合併（都改 `browse.rs`） | 上面 2 個合併後開發；0.3.0 切線後合併 |
| D1～ | Disney+ 登入、目錄、播放、license。依 D0 結論由 lead 拆分。 | D0、TD-MULTISRC | D0 完成後 |
| M1 | 首頁依服務分區（每個服務各自幾排）。 | TD-MULTISRC、sa 需求 | TD-MULTISRC 合併後 |
| M2 | 合併搜尋，結果用文字標示來源。 | M1 | M1 之後 |
| M3 | 播放分派：選片後走該服務的播放與 license。 | M1、Disney+ 播放任務 | D1～ 之後 |
| M4 | 租約工具分服務計算名額。 | D0 的名額結論 | D0 之後 |
| M5 | 登入失效：片子照樣列出，點選時導到該服務的重新登入。 | M1 | M1 之後 |
| M6 | 移除與加回服務。 | M1 | M1 之後 |

- 任務編號與 `tasks/backlog.md`（pm 登錄，0.4.0）相同。TD-MULTISRC 由 pm 登錄。

### 關於「在 v0.3.0 的 B 系列預留結構」

- B1～B4 已經合併。在 0.3.0 範圍凍結期間改 browse 的結構，會增加 0.3.0 的回歸風險。
- lead 建議：TD-MULTISRC 列 0.4.0，在 DEF-SUB-BG 與 DEF-RELEASE-LOG 之後開發（避免 3 個任務同時改 `browse.rs`），0.3.0 切線後合併，排在 0.4.0 的第 1 個。之後的 B 系列修正與 M 系列都建立在這個結構上，不需要重寫畫面。
- 是否改列 0.3.0，由 pm 決定。

## 3. D0：Disney+ 研究範圍

只讀公開資料與參考實作的原始碼，不送請求到 Disney+，不用使用者帳號。每一項寫出結論、證據來源與「不確定」的部分。

1. 登入與 token：登入流程、token 種類、更新方式、裝置註冊。可否比照 `nfplay login` 由使用者自己在 herdr pane 輸入。
2. 串流格式：HLS（m3u8）的結構、分段格式（fMP4 或 TS）、音訊與字幕軌。
3. 加密：`cbcs` 模式。本機 CDM 的 `DecryptAndDecodeFrame` 能否處理 `cbcs`（看 CDM 版本與介面）。如果只能用「只解密」的路徑，這個服務**不可行**，不尋找繞過方法（硬界線）。
4. license：請求與回應格式、伺服器網址的取得方式、釋放（release）機制、同時播放名額的錯誤碼。
5. 解析度：Linux 上 Widevine L3 的上限（可能 720p）與判斷方式。
6. 目錄 API：首頁各排、詳細資料、季與集、搜尋、繼續觀看。
7. 同時播放名額與錯誤碼。
8. 設定檔 API：列出、切換、PIN（第 8 節的共用選單要用）。
9. 結論：每一項判定「可行」「有條件可行」「不可行」。

## 4. TD-MULTISRC：結構

1. 新增 `ServiceId`（目前只有 Netflix 1 個值）與 `TitleKey { service: ServiceId, id: String }`。
2. browse 的狀態、快取鍵、選片後的播放請求改用 `TitleKey`。Netflix 的 `Catalog` 在邊界把 `u64` 轉成字串，內部不變。
3. browse 持有「服務 → `Source`」的對照表，目前只有 1 筆。首頁的排、搜尋結果帶 `ServiceId`。
4. 播放分派：選片後依 `ServiceId` 選播放與 license 的實作。目前只有 Netflix。
5. 不改畫面、不改輸出的 log 字串、不改行為。驗收：現有測試全部通過，`tools/regress.sh` 和 main 比較全部 PASS。

## 5. 界線（沿用 Netflix 的硬界線）

- 影片只走 CDM `DecryptAndDecodeFrame`。不取出、不印出、不儲存金鑰。不嘗試只解密。
- 解碼後的畫面與解密後的音訊只留在程序記憶體中。
- 不讀取、不印出各服務的登入資料。登入由使用者自己在 herdr pane 輸入。
- 介面不放任何服務的商標、logo、品牌配色。
- 開發測試只用公開測試內容。各服務的實測只由 qa 執行，用各自的租約。

## 6. 待決定

| 項目 | 問題 | 決定者 |
|---|---|---|
| 來源標示 | 使用者要「只用文字標示來源」。現有規則是介面不使用服務的商標，E123 訊息也不含服務名稱。來源標示能不能寫服務名稱的純文字，或要用中性代稱（例如「服務 A」）。 | pm、sa（必要時 coordinator 轉使用者） |
| 登入失效時列出片子 | 登入失效時無法向該服務取目錄。「片子照樣列出」需要把目錄資料快取到磁碟（不含登入資料與金鑰）。快取的期限與位置。 | sa 寫需求，lead 定做法 |
| 移除服務 | 移除與加回的設定存在哪裡（建議 `~/.config/nfview/`，不放在 `~/.config/nfplay/`）。移除時是否同時刪除該服務的登入資料。 | sa、pm |
| Disney+ 帳號 | D1 之後的實測需要使用者的 Disney+ 帳號。 | coordinator |

## 7. 已決定（2026-12-14）

pm 的決定見 `handoff/KICKOFF-pm.md`「pm 決定：多服務規畫第 6 節的待決定項目」。lead 依此決定做法：

| 項目 | 決定 |
|---|---|
| 來源標示 | 服務名稱的純文字（pm）。只用在來源標示與登入提示。其他訊息照 DEF-BRAND-TEXT 不寫服務名稱。sa 修改 REQ-BRW-072。 |
| 服務設定檔 | `$XDG_CONFIG_HOME/nfview/services.json`，沒有設定時用 `~/.config/nfview/services.json`。格式是 JSON（沿用現有的 `serde_json`，不加相依套件），例如 `{"version":1,"services":{"netflix":{"enabled":true}}}`。檔案不存在時，所有已登入的服務都算加入。檔案權限 0600。不放任何登入資料。 |
| 移除服務 | 只把 `enabled` 改成 `false`，不刪除登入資料（pm）。加回時不用重新登入。 |
| 登入失效時的目錄快取 | 位置 `$XDG_CACHE_HOME/nfview/catalog/<服務>/home.json`（沿用 `poster.rs` 的快取目錄規則）。每次成功取得首頁後覆寫。內容只有片名、id、排名、海報網址（不含查詢參數）與取得時間，不含 cookie、token、`authURL`、金鑰。期限由 sa 寫進需求；需求寫出前，lead 預設 7 天，超過期限不顯示。 |
| Disney+ 帳號 | coordinator 處理。D0 不需要帳號。D1 之後的實測需要。 |

## 8. 設定檔（profile）選擇（多服務共用）

來源：使用者需求（coordinator 轉達，2026-12-14）。補充：選擇與切換一律在 GUI 用選單完成，不只靠命令列參數或環境變數。Disney+ 登入後同樣要先選設定檔，選單多服務共用。現況：`src/catalog.rs` 用登入 session 目前的 `profile_guid`（`userInfo/data/userGuid`，`docs/catalog/api.md` 1.2 節），沒有選擇畫面。

### 8.1 任務拆分

| 任務 | 內容 | 依賴 | 時間 |
|---|---|---|---|
| P0 | Netflix 設定檔研究，補進 `docs/catalog/api.md` 新的一節。只讀參考實作原始碼，不送請求。 | 無 | 0.4.0 第 1 批，和 D0 同時 |
| D0 第 8 項 | Disney+ 設定檔 API（列出、切換、PIN），寫在 D0 的研究文件。 | 無 | 和 D0 一起 |
| P1 | Netflix 設定檔：catalog 與 MSL（列出、切換、記住選擇，切換後目錄、繼續觀看、清單、播放進度回報、license 都用選定的設定檔），加上共用的設定檔選單。backlog 是 1 個任務，lead 派工時可以拆成「catalog 與 MSL」「選單畫面」2 張 issue。 | P0、TD-MULTISRC | P0 完成後 |
| Disney+ 設定檔 | 用同一個選單接上 Disney+。 | P1、Disney+ 登入任務 | D0 拆分時排入 |

### 8.2 P0 要回答的問題

1. 列出設定檔：資料來源（`profilesList` 等路徑或頁面資料）、欄位（guid、名稱、是否有 PIN、是否兒童）。
2. 切換：`/api/shakti/mre/profiles/switch`（`docs/catalog/api.md` 2.7 節）的請求與回應。切換後 cookie 與 `authURL` 是否改變、要不要重讀 `/browse`。
3. MSL：切換後 MSL 的使用者認證（user id token）要不要重新取得。license 與播放進度回報（B4）用的是哪個設定檔。
4. PIN：有 PIN 的設定檔怎麼驗證（請求格式）。錯誤時的回應。
5. 切換是否影響同一帳號在其他裝置的目前設定檔。

### 8.3 lead 的做法（P1 依 P0 與 D0 結論調整）

- 共用選單：
  - 設定檔屬於服務。`Source`（TD-MULTISRC）加「列出設定檔」「切換設定檔」2 個方法，每個服務各自實作。選單畫面只呼叫這 2 個方法，不知道是哪個服務。
  - 第一次開選片畫面時：每個還沒選設定檔的服務各顯示 1 次選擇畫面。
  - 選擇畫面的標題寫服務名稱（pm 的來源標示例外）。
  - 選片畫面：每個服務有自己的切換選單，切換只影響該服務的分區。
  - 目錄快取（第 7 節）與 browse 的快取鍵要包含設定檔 id，切換後不顯示上一個設定檔的資料。快取路徑改為 `catalog/<服務>/<設定檔 id 的雜湊>/home.json`，不用明文 id。
- 記住選擇：存在服務設定檔 `services.json`（第 7 節）的 `profile` 欄位，例如 `{"netflix":{"enabled":true,"profile":"<guid>"}}`。只存 guid，不存名稱以外的個人資料，不存 PIN。多服務時每個服務各自 1 個欄位。
- 啟動時：設定的 guid 不在帳號的設定檔清單中（使用者已在網頁版刪除），回到選擇畫面。
- PIN：
  - 由使用者在 nfview 的畫面輸入。輸入框遮蔽字元。
  - PIN 只放在送出請求所需的記憶體中，送出後清除。不寫 log、不寫檔、不放進錯誤訊息。
  - agent 不向使用者索取 PIN，也不在對話中轉述。
- 驗收：
  - 開發測試用假的 Http 回應（清單、切換、PIN 正確與錯誤）。
  - qa 用沒有 PIN 的設定檔做真實帳號驗收。
  - 有 PIN 的設定檔需要使用者自己輸入。依「自主出版」規則不擋出版。

## 9. 名稱與輸入方式定案（回覆 sa，`docs/requirements/multi-service.md`，bc1b4c8）

| 項目 | 定案 |
|---|---|
| 服務 id | `netflix`、`disney`、`youtube`（lead 決定 68）。用在 `ServiceId`、`services.json` 的鍵、注入變數、log。 |
| log 欄位 | `service=<服務 id>`，例如 `service=disney`。 |
| 登入失效注入 | `NFVIEW_FAKE_AUTH_EXPIRED=<服務 id>[,<服務 id>]`（採用 sa 的暫定名稱）。只改變程式對登入狀態的判斷，不改登入資料檔。 |
| 目錄錯誤注入 | 沿用 `NFVIEW_INJECT_NET_ERR=<開始秒數>:<持續秒數>:<範圍>`。新增範圍 `catalog.<服務 id>`，例如 `catalog.disney`。現有的 `catalog` 範圍改成「所有服務的目錄」。 |
| 目錄延遲注入 | 新增 `NFVIEW_INJECT_NET_DELAY=<開始秒數>:<持續秒數>:<延遲毫秒>:<範圍>`，範圍和 `NFVIEW_INJECT_NET_ERR` 相同。REQ-MSV-002 用 `0:30:10000:catalog.disney`。 |
| Disney+ 播放錯誤注入 | `NFVIEW_FAKE_LICENSE_ERR=<服務 id>:<quota|region|auth>`（REQ-DSN-014）。只對公開測試內容有作用，和 `NFVIEW_FAKE_E123` 相同。 |
| 重新登入的輸入方式 | **終端機指令。** 畫面不放帳號密碼欄位。 |

### 重新登入（REQ-MSV-041、043）

- 重新登入畫面顯示 3 項：
  - 登入提示，例如「請重新登入 Disney+」。
  - 要在終端機執行的指令。Netflix 是 `nfplay login`，Disney+ 依 D0 結論。
  - 「重新檢查」與「取消」2 個按鈕。
- 使用者在終端機執行登入指令，自己輸入登入資料。nfview 不接觸帳號密碼。
- nfview 每 2 秒檢查該服務的登入資料檔有沒有更新（只看修改時間，不讀內容）。有更新或使用者按「重新檢查」時，重新載入登入資料，再試 1 次。成功後回到選片畫面，開始播放使用者點選的片子，不用重新啟動程式。
- 理由：nfview 不處理帳號密碼，登入流程沿用現有的登入工具，畫面也不用存放或遮罩機密。
- REQ-MSV-041 的「輸入 `TESTVALUE123`，畫面只顯示遮罩字元」不適用。改成：畫面顯示正確的指令，按「取消」回到選片畫面。PIN 輸入框（第 8 節）仍在畫面上，遮罩的驗收移到 PIN。

### 測試用的登入資料檔（M5 派工時寫進 issue）

- 測試一律把 `XDG_CONFIG_HOME` 設成新建的暫存目錄（例如 `mktemp -d`），不碰使用者的 `~/.config/nfplay/` 與 `~/.config/nfview/`。`msl::config_dir()` 已經讀 `XDG_CONFIG_HOME`。
- 在暫存目錄放假的登入資料檔（內容是假值，例如 `{"test":true}`）。用 `touch` 改修改時間，觸發 REQ-MSV-042 的重新載入。
- 真實的登入資料檔只由 nfplay、nfview 自己讀。agent 不讀、不印、不複製。

## 10. roadmap 的研究任務（`docs/multiservice/roadmap.md`）

roadmap 由 coordinator 起草，pm 維護排序。lead 依它規畫研究任務：

1. **D0 是範本。** D0 的 9 個問題（第 3 節）就是每個服務的研究範本。D0 完成後，lead 把它整理成 `docs/multiservice/research-template.md`。之後每個服務的研究任務叫 `R-<服務 id>`，文件放 `docs/<服務 id>/research.md`。
2. **先回答共用的問題。** 「本機 CDM 的 `DecryptAndDecodeFrame` 能不能處理 `cbcs`」對所有用 HLS 與 `cbcs` 的服務都相同。D0 回答後，其他服務的研究不再重查，只確認該服務用的加密模式。
3. **一次最多 1 個研究任務。** 研究任務只讀公開資料，不需要帳號，但會占 swe 名額。v0.3.0、v0.4.0 的任務優先。
4. **順序依 pm 的排序。** 使用者決定（2026-12-14）：依用戶數排名，前面的先做。pm 依此重排 roadmap，lead 依序派 `R-<服務 id>`。
5. **只在美國上架的服務。** 使用者人在台灣，不能實測，也不用 VPN 改地區。這類服務依排序照樣做研究任務。研究完成後，開發任務先不派，等使用者能實測時再排。理由：沒有實測，播放與 license 的驗收都做不了，依「自主出版」只能判 Redo。
6. **研究不可行時停止。** 結論是「只能走只解密的路徑」或「要繞過 license 規則」時，判定不可行，記在 roadmap，不尋找替代方法。

- YouTube（一般影片、租借、Premium）排在所有服務的第 1 個，不依用戶數（使用者決定，2026-12-14，取代「排最後」）。研究任務是 R-youtube，範圍見 lead 決定 66。
- 沒有 DRM 的內容（Tubi 等免費服務、YouTube 一般影片）：可以用 libav 解碼，只限串流完全沒有加密（lead 決定 54，`handoff/KICKOFF-lead.md`）。有任何加密（含 HLS `AES-128`、ClearKey）一律只走 CDM 或判定不支援。研究範本加 1 項：每種內容的加密狀態與判斷方式。

### 待決定

| 項目 | 問題 | 決定者 |
|---|---|---|
| 片源查詢服務 | JustWatch、Reelgood 的 API 授權條款要確認。這不是播放服務，研究範本不適用，lead 另寫研究項目。 | pm 排序後 lead 規畫 |
| 直播與 SSAI 廣告 | 直播頻道與伺服器插入廣告（SSAI）是另一套功能，現有 engine 沒有。排在最後，需要時另做架構研究。 | pm |
