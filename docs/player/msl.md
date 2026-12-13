# Netflix MSL 協定（依 plugin.video.netflix 整理）

本文件是 `msl` 模組的單一事實來源。內容只取自參考實作的原始碼，沒有對 netflix.com 實測。

## 0. 來源與標記

| 項目 | 值 |
|---|---|
| Repo | https://github.com/CastagnaIT/plugin.video.netflix |
| Commit | `7accc24cfbf2bf798c037996119e08e6334d64cb`（2025-08-24，「Version bump (1.23.5)」） |
| 本機副本 | `/tmp/claude-1000/-home-foxdie-Projects/0677efdc-61d8-4ec5-ba4d-a59c81b8fed0/scratchpad/ref/plugin.video.netflix`（暫存，可能消失） |

引用格式：`檔名:行號`。路徑字首省略如下：

- `msl/` = `resources/lib/services/nfsession/msl/`
- `utils/` = `resources/lib/utils/`
- `common/` = `resources/lib/common/`
- `session/` = `resources/lib/services/nfsession/session/`

標記：

- **[不確定]**：原始碼沒有直接證明，是推論。
- **[Android]**：只在 Android 路徑使用。本專案不實作。
- **[附加元件特有]**：只為了配合 Kodi InputStream Adaptive（ISA），Rust 播放器不一定需要。

本專案對應的附加元件路徑是「非 Android（`platform == 'linux'`）」：`DefaultMSLCrypto` + `NETFLIXID` 使用者認證 + manifest 版本 `default`（v2，licensedManifest）。

---

## 1. 前置資料：從 /browse 頁面取得的值

MSL 請求用到的版本字串都不是寫死的。附加元件先 `GET https://www.netflix.com/browse`（帶 cookie），再從 HTML 解析 `netflix.reactContext = {...};</script>`（regex `netflix\.reactContext\s*=\s*(.*?);\s*</script>`，DOTALL）（`utils/website.py:59`、`utils/website.py:282-304`）。

reactContext 是 JS 物件字面值，含 `\xNN` 跳脫。附加元件的處理方式見 `utils/website.py:289-297`（先保護 `\"`、`\s`、`\r`、`\n`、`\t`、`\p`，再 `unicode_escape`，再補跳脫反斜線）。Rust 實作要做同等處理，否則 JSON 解析失敗。

| 本文代號 | reactContext 路徑 | 用途 | 引用 |
|---|---|---|---|
| `website_esn` | `models/esnAccessor/data/esn` | ESN 的字首來源 | `utils/website.py:38`、`:90-91` |
| `build_identifier` | `models/serverDefs/data/BUILD_IDENTIFIER` | URL query `uiversion` | `utils/website.py:37`、`:89` |
| `locale_id` | `models/geo/data/preferredLocale` 的 `.id`；缺少時用 `en-US` | header `capabilities.languages` | `utils/website.py:39`、`:92-97` |
| `ui_version` | `models/playerModel/data/config/ui/initParams/uiVersion` | manifest `uiVersion` | `utils/website.py:50` |
| `browser_info_version` | `models/playerModel/data/config/core/initParams/browserInfo/version` | query `browserversion`（轉小寫）、body `platform` | `utils/website.py:51` |
| `browser_info_os_name` | `.../browserInfo/os/name` | query `osname`（轉小寫）、body `osName` | `utils/website.py:52` |
| `browser_info_os_version` | `.../browserInfo/os/version` | query `osversion`、body `osVersion` | `utils/website.py:53` |
| `client_version` | `models/playerModel/data/config/core/assets/core` 的 URL，用 regex `-([0-9\.]+)\.js.*$` 取出；失敗時用 `6.0049.787.911` | body `clientVersion` | `utils/website.py:49`、`:99-105` |
| `user_guid` / `owner_guid` | `models/userInfo/data/userGuid` / `guid` | 只在 USER_ID_TOKEN 路徑使用 | `utils/website.py:28-29` |
| profile `language` | falcorCache `profilesList` → `summary.language` | request data `languages` | `utils/website.py:132-158`、`msl/msl_request_builder.py:49` |

注意兩個容易混淆的值：

- URL query `uiversion` = `build_identifier`（例如 `vdeb953cf`）（`msl/msl_utils.py:232`）。
- body `uiVersion` = `ui_version`（`msl/msl_handler.py:262`）。
- body `platform` 填的是 `browser_info_version`（瀏覽器版本字串），不是作業系統名稱（`msl/msl_handler.py:265`）。

---

## 2. HTTP 層

### 2.1 端點

`msl/msl_utils.py:25-35`：

| 鍵 | URL |
|---|---|
| `manifest` | `https://www.netflix.com/msl/playapi/cadmium/licensedmanifest/1` |
| `license` | `https://www.netflix.com/nq/msl_v1/cadmium/pbo_licenses/%5E1.0.0/router` |
| `events` | `https://www.netflix.com/msl/playapi/cadmium/event/1` |
| `logblobs` | `https://www.netflix.com/msl/playapi/cadmium/logblob/1` |
| `manifest_v1`（舊版，預設不用） | `https://www.netflix.com/nq/msl_v1/cadmium/pbo_manifests/%5E1.0.0/router` |

`%5E` 是 `^`，要原樣送出，不要再編碼一次。

金鑰交換（handshake）POST 到 `manifest` 端點，**不帶 query**（`msl/msl_requests.py:61`）。

### 2.2 Query 參數

其他請求都加上 `create_req_params(req_name)` 產生的 query，順序固定（`msl/msl_utils.py:223-238`）：

```
?reqAttempt=<n>&reqName=<req_name>&clienttype=akira&uiversion=<build_identifier>
 &browsername=chrome&browserversion=<browser_info_version 小寫>
 &osname=<browser_info_os_name 小寫>&osversion=<browser_info_os_version>
```

- 用 `urlencode` 編碼。`reqName` 中的 `/` 會變成 `%2F`。
- `reqAttempt` 從 1 開始。連線錯誤時重試，最多 3 次，每次加 1（`msl/msl_requests.py:196-218`）。
- `reqName` 的值：

| 請求 | `reqName` | 引用 |
|---|---|---|
| manifest | `prefetch/licensedManifest` | `msl/msl_handler.py:318` |
| license | `license` | `msl/msl_handler.py:346` |
| release license | `release/license` | `msl/msl_handler.py:399` |
| event | `events/<start\|stop\|keepAlive\|engage>` | `msl/events_handler.py:82` |
| logblob | `bind` | `msl/msl_requests.py:84` |

### 2.3 HTTP 標頭

MSL POST 的標頭（`msl/msl_requests.py:34-39`）：

```
User-Agent: <見下>
Content-Type: text/plain
Accept: */*
Host: www.netflix.com
```

另外，附加元件用同一個 `requests.Session` 送出，所以還會帶上：

- Session 預設標頭 `Accept-Encoding: gzip, deflate, br`（`session/base.py:47-51`）。
- cookie jar 中所有 www.netflix.com 的 cookie（`NetflixId`、`SecureNetflixId`、`nfvdid` 等）。**[不確定]** 伺服器是否需要 Cookie 標頭。MSL 層的認證已經在 `userauthdata` 中。保守做法是兩者都送。

逾時 4 秒（`msl/msl_requests.py:209`）。HTTP 非 2xx 時拋錯（`:219`）。

User-Agent，x86_64 Linux（`common/device_utils.py:123-160`）：

```
Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/108.0.0.0 Safari/537.36
```

UA 決定網站給哪一種 ESN 字首（`common/device_utils.py:125-127`）。UA、ESN 字首、`browser_info_*` 三者要一致。

---

## 3. ESN（非 Android）

### 3.1 格式

`<字首><30 個字元>`。

- 字首：取 `website_esn` 用 `-` 切成 3 段，取前 2 段再加 `-`，例如 `NFCDCH-02-`（`utils/esn.py:112-116`）。字首由網站依 UA 決定。
- 尾段：30 個字元，從 `ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789` 用 CSPRNG（`secrets.choice`）隨機取（`utils/esn.py:117-122`）。

### 3.2 產生與輪替

- 第一次（或登出後）：`set_esn()` 直接用網站給的 `website_esn`，並記下 `esn_timestamp`（`utils/esn.py:31-44`、`msl/msl_handler.py:95-96`）。
- 之後每次要 manifest 前呼叫 `regen_esn(esn)`（`msl/msl_handler.py:98`）。條件與動作如下（`utils/esn.py:57-89`）：
  - 條件：`esn_auto_generate` 為真，且目前 ESN 已用超過 72000 秒（20 小時）。
  - 動作：`generate_esn(esn[:-30])`。保留原字首，換掉最後 30 字元。
- 理由（附加元件的註解）：2022-12 起，同一個 ESN 用超過約 20 小時，Netflix 會把解析度限制在 540p（`utils/esn.py:63-66`）。
- `esn_auto_generate` 預設為真（`utils/esn.py:67`）。從 1.22.1 以前版本升級時，附加元件對非 L1 裝置關閉這個設定（`resources/lib/upgrade_controller.py:137-141`）。全新安裝在 Linux 上保持開啟（`resources/lib/config_wizard.py:36-37` 只對 Android 關閉）。

換 ESN 會觸發新的金鑰交換（mastertoken 綁定 ESN，見 4.5）。

**[Android]** `NFANDROID1-PRV-...` / `NFANDROID2-PRV-...` 格式與 64 字元尾碼（`utils/esn.py:92-228`）。本專案不用。

---

## 4. 金鑰交換（DefaultMSLCrypto）

### 4.1 RSA 金鑰

- 產生 RSA 2048 位元金鑰對（`msl/default_crypto.py:54`）。
- 私鑰以 PEM 再 base64 存入 `msl_data.json` 的 `rsa_key`，之後重複使用（`msl/default_crypto.py:42-57`、`:109-114`）。

### 4.2 請求

POST `https://www.netflix.com/msl/playapi/cadmium/licensedmanifest/1`（無 query）。本體是兩個 JSON 物件直接相連，中間沒有分隔字元（`msl/msl_request_builder.py:62-74`）。

第 1 個物件（header），用 `sort_keys=True` 序列化：

```json
{
  "entityauthdata": {"authdata": {"identity": "<ESN>"}, "scheme": "NONE"},
  "headerdata": "<base64(headerdata JSON)>",
  "signature": ""
}
```

headerdata（明文，不加密）（`msl/msl_request_builder.py:85-106`、`msl/default_crypto.py:58-67`）：

```json
{
  "messageid": <0..2^52 的隨機整數>,
  "renewable": true,
  "capabilities": {"languages": ["<locale_id>"], "compressionalgos": []},
  "keyrequestdata": [{
    "scheme": "ASYMMETRIC_WRAPPED",
    "keydata": {
      "publickey": "<base64(公鑰 DER)>",
      "mechanism": "JWK_RSA",
      "keypairid": "rsaKeypairId"
    }
  }]
}
```

- `publickey`：PyCryptodome `publickey().exportKey(format='DER')`，即 X.509 SubjectPublicKeyInfo DER，再用標準 base64（有 padding）。
- handshake 的 headerdata 沒有 `sender`，也沒有 `userauthdata`（`msl/msl_request_builder.py:100-104`）。

第 2 個物件（payload，不加密）（`msl/msl_request_builder.py:108-122`）：

```json
{
  "payload": "<base64({\"messageid\": <同上>, \"data\": \"\", \"sequencenumber\": 1, \"endofmsg\": true})>",
  "signature": ""
}
```

### 4.3 回應與金鑰解開

1. 依 6.1 拆開回應。第 1 個物件是 header（或錯誤）。
2. `header.headerdata` 做 base64 解碼後**直接是 JSON**，不是加密信封（`msl/msl_requests.py:62`，`enveloped=False`）。
3. 取 `keyresponsedata`（`msl/base_crypto.py:62-68`）：

```json
{
  "keyresponsedata": {
    "mastertoken": {"tokendata": "<base64 JSON>", "signature": "<base64>"},
    "keydata": {
      "encryptionkey": "<base64(RSA-OAEP 密文)>",
      "hmackey": "<base64(RSA-OAEP 密文)>"
    }
  }
}
```

   **[不確定]** `keyresponsedata` 還有 `scheme`、`keydata.keypairid` 等欄位，附加元件不讀。

4. 解開每把金鑰（`msl/default_crypto.py:100-125`）：
   1. 標準 base64 解碼。
   2. RSA-OAEP 解密。PyCryptodome `PKCS1_OAEP.new(key)` 的預設值：雜湊 SHA-1、MGF1-SHA-1、空 label。
   3. 明文是 JWK JSON。取 `k` 欄位。
   4. `k` 是 base64url，可能沒有 padding。補 `=` 到 4 的倍數，再用 base64url 解碼。
5. 結果：
   - `encryption_key`：AES-CBC 金鑰。**[不確定]** 長度應為 16 位元組（AES-128，依 MSL 規格）。附加元件不檢查長度。
   - `sign_key`：HMAC-SHA256 金鑰。**[不確定]** 長度應為 32 位元組。
6. handshake 回應的 payload 不處理。header 的 `signature` 不驗證。
7. 存檔並清掉所有 user id token（`msl/msl_requests.py:70-71`）。

### 4.4 Mastertoken

`tokendata` 是 base64 JSON。附加元件讀的欄位（`msl/base_crypto.py:70-78`）：

| 欄位 | 用途 |
|---|---|
| `serialnumber` | 存下，不另外使用 |
| `sequencenumber`（缺少時為 0） | 加密信封 `keyid` 的一部分 |
| `renewalwindow` | Unix 秒。只算出 `is_renewable`，沒有實際續期 |
| `expiration` | Unix 秒。`expiration <= now` 時視為過期 |

mastertoken 物件本身（`{"tokendata", "signature"}`）原樣放進之後每個請求 header 的 `mastertoken` 欄位。

### 4.5 何時重做金鑰交換

每次 `chunked_request` 前檢查（`msl/msl_requests.py:91-108`）。下列任一條件成立就重做：

- 沒有 mastertoken。
- mastertoken 已過期（`msl/base_crypto.py:132-134`）。
- 目前 ESN 不等於 mastertoken 綁定的 ESN（`bound_esn`）。

### 4.6 續期（renewal）

**沒有實作。** header 一律送 `renewable: true`，但一般請求不帶 `keyrequestdata`。附加元件忽略回應中的新 mastertoken 與 `keyresponsedata`（`msl/msl_requests.py:228-231`、`:239-242`）。`compare_mastertoken` 有寫但沒有呼叫（`msl/base_crypto.py:41-60`）。實際行為是：過期就重做完整 handshake。

### 4.7 持久化（msl_data.json）

`msl/base_crypto.py:80-90`、`msl/default_crypto.py:109-114`：

```json
{
  "tokens": {"mastertoken": {"tokendata": "...", "signature": "..."}},
  "encryption_key": "<base64>",
  "sign_key": "<base64>",
  "rsa_key": "<base64(PEM 私鑰)>",
  "bound_esn": "<ESN>",
  "user_id_tokens": {"<profile guid>": {"tokendata": "...", "signature": "..."}}
}
```

這個檔案含工作階段金鑰與 token。Rust 版要用權限 600 存放，不進 log。

---

## 5. 一般 MSL 訊息（請求）

### 5.1 加密原語

| 項目 | 值 | 引用 |
|---|---|---|
| 加密 | AES-CBC，`encryption_key`，IV 每次隨機 16 位元組，PKCS#7 padding（區塊 16） | `msl/default_crypto.py:69-88` |
| 簽章 | HMAC-SHA256(`sign_key`, 訊息 UTF-8 位元組)，輸出標準 base64 | `msl/default_crypto.py:95-98` |
| base64 | 全部用標準 base64（`+/`，有 padding）。唯一例外是 JWK 的 `k`（base64url） | 各處 |

加密信封（envelope）是一個 JSON 字串（`msl/default_crypto.py:82-88`）：

```json
{
  "ciphertext": "<base64(AES-CBC 密文)>",
  "keyid": "<ESN>_<mastertoken sequencenumber>",
  "sha256": "AA==",
  "iv": "<base64(16 位元組 IV)>"
}
```

`sha256` 固定為 `"AA=="`。

**簽章對象是信封 JSON 字串本身**（base64 之前的位元組），不是 base64 字串（`msl/msl_request_builder.py:76-83`、`:117-121`）。Rust 實作要先產生信封字串，再用同一份位元組做 HMAC 與 base64。

### 5.2 本體結構

本體 = header JSON + payload JSON，直接相連（`msl/msl_request_builder.py:56-59`）。

Header 物件（`msl/msl_request_builder.py:76-83`）：

```json
{
  "headerdata": "<base64(信封 JSON)>",
  "signature": "<base64(HMAC(信封 JSON))>",
  "mastertoken": {"tokendata": "...", "signature": "..."}
}
```

信封中加密的 headerdata 明文（`msl/msl_request_builder.py:85-106`）：

```json
{
  "messageid": <0..2^52 的隨機整數>,
  "renewable": true,
  "capabilities": {"languages": ["<locale_id>"], "compressionalgos": []},
  "sender": "<ESN>",
  "userauthdata": { ...見第 7 節... }
}
```

- `messageid`：每則訊息用 `SystemRandom().randint(0, 2**52)` 重新產生（`:90`）。
- `compressionalgos` 一律是空陣列，所以請求不壓縮（`:96`）。

Payload 物件（`msl/msl_request_builder.py:108-122`）：

```json
{
  "payload": "<base64(信封 JSON)>",
  "signature": "<base64(HMAC(信封 JSON))>"
}
```

信封中加密的 payload 明文：

```json
{
  "messageid": <與 header 相同>,
  "data": "<base64(request data JSON)>",
  "sequencenumber": 1,
  "endofmsg": true
}
```

附加元件的請求一律只有 1 個 payload chunk（`sequencenumber` 1、`endofmsg` true）。

### 5.3 Request data

`data` 欄位解碼後的 JSON（`msl/msl_request_builder.py:42-53`）：

```json
{
  "version": 2,
  "url": "<見各請求>",
  "id": <int(time.time() * 1e8)>,
  "languages": ["<profile language，例如 en-US>"],
  "params": <見各請求>,
  "echo": "<字串，預設空字串>"
}
```

注意 `id` 是秒乘 10^8（不是毫秒），約 18 位數。

---

## 6. 回應處理

### 6.1 拆分

回應本體是多個 JSON 物件直接相連。附加元件把 `}{` 換成 `},{`，外面包 `[...]`，再整體解析（`msl/msl_requests.py:247-257`）。

- 第 1 個物件是 header 或錯誤。
- 含 `payload` 鍵的物件是 payload chunk。

**移植建議**：用 `serde_json::Deserializer::from_str(body).into_iter::<Value>()` 逐一解析相連的物件。字串替換法在內容中出現 `}{` 時會壞。

### 6.2 錯誤偵測

`msl/msl_requests.py:260-296`。下列情況視為錯誤：

| 情況 | 位置 | 訊息與代碼 |
|---|---|---|
| 第 1 個物件含 `errordata` | MSL 層錯誤 | `errordata` 是 base64 JSON，取 `errormsg`、`internalcode` |
| 解密後物件含 `error` | manifest 錯誤 | `error.errorDisplayMessage`、`error.bladeRunnerCode` |
| 解密後 `result` 是陣列，且 `result[0]` 含 `error` | license 錯誤 | `result[0].error.errorDisplayMessage`、`.bladeRunnerCode` |

附加元件處理的已知錯誤字串（`msl/msl_handler.py:100-125`、`msl/msl_requests.py:64-68`、`msl/msl_handler.py:353-362`）：

- `Email or password is incorrect`：使用者改了密碼，或 Netflix 重設了密碼。清掉憑證與 user id token。
- `User must login again`：使用者執行過「登出所有裝置」。
- `User authentication data does not match entity identity`：**[Android]** 已知問題。
- `internalcode` 207006（handshake 驗證失敗）：**[Android]** 專屬提示。
- license 錯誤 1044：Windows/macOS 已知無法播放。Linux 不特別處理。

### 6.3 Header 解密

`msl/msl_request_builder.py:124-131`：

1. `header.headerdata` 標準 base64 解碼，得到信封 JSON。
2. 取 `iv`、`ciphertext`（都是標準 base64），AES-CBC 解密，去除 PKCS#7 padding。
3. 明文是 JSON。如果含 `useridtoken`，存起來（`msl/msl_requests.py:233-238`）。

### 6.4 Payload 解密與組合

`msl/msl_requests.py:299-320`。依收到的順序處理每個 chunk：

1. `payload` 標準 base64 解碼，得到信封 JSON。
2. `iv`、`ciphertext` 解碼後 AES-CBC 解密，去除 padding。
3. 明文是 JSON：`{"messageid", "sequencenumber", "data", "compressionalgo"?, "endofmsg"?}`。
4. `data` 標準 base64 解碼。
5. 如果 `compressionalgo == "GZIP"`，用 gzip 格式解壓（zlib `wbits = 16 + MAX_WBITS`）。
6. 以 UTF-8 字串串接到緩衝區。

全部 chunk 串接完，整份字串解析成 JSON。結果的 `result` 欄位才是業務資料（`msl/msl_requests.py:192`）。

附加元件**不做**的事：

- 不驗證回應 header 或 payload 的 `signature`（DefaultMSLCrypto 沒有 `verify`）。
- 不依 `sequencenumber` 排序，也不檢查 `endofmsg` 或 `messageid`。

移植時可以加上 HMAC 驗證與順序檢查，但這不是伺服器要求的行為。

---

## 7. 使用者認證

### 7.1 NETFLIXID（本專案使用）

非 Android 平台預設用這個方案（`msl/msl_requests.py:177-178`）。加在每個一般請求的 headerdata（`msl/msl_request_builder.py:164-173`）：

```json
"userauthdata": {
  "scheme": "NETFLIXID",
  "authdata": {
    "netflixid": "<cookie NetflixId 的值>",
    "securenetflixid": "<cookie SecureNetflixId 的值>"
  }
}
```

- 值直接取自 cookie jar（`session.cookies['NetflixId']`），不做 URL 解碼或其他轉換。瀏覽器中這兩個值通常含 `%3D`、`%26` 等字元，要**原樣**送出。**[不確定]** 若使用者匯出工具已經解碼，伺服器是否接受。保守做法是保留瀏覽器中的原始字串。
- 網站登入時檢查的 cookie 是 `nfvdid`、`SecureNetflixId`、`NetflixId`（`session/cookie.py:18`）。MSL 只用後兩個。
- profile：NETFLIXID 方案使用網站工作階段目前的 profile（`msl/msl_request_builder.py:165-166` 的註解）。要換 profile，先用網站 API 切換：`GET https://www.netflix.com/api/shakti/mre/profiles/switch?switchProfileGuid=<guid>&_=<ms>&authURL=<authURL>`，再重新抓 /browse（`resources/lib/services/nfsession/nfsession_ops.py:96-130`、`session/endpoints.py:80-85`）。**[不確定]** 切換後 cookie 會更新，Rust 版要把新的 Set-Cookie 寫回。

### 7.2 User id token

- 回應的解密 header 可能含 `useridtoken`（`{"tokendata", "signature"}`）。附加元件依 profile guid 存起來（`msl/msl_requests.py:233-238`、`msl/base_crypto.py:108-119`）。NETFLIXID 路徑下存到 owner profile 的 guid（`save_uid_token_to_owner=True`，`msl/msl_requests.py:191`）。
- `tokendata` 是 base64 JSON，`expiration` 是 Unix 秒。剩不到 300 秒視為過期（`msl/base_crypto.py:126-130`）。
- 每次 handshake 後全部清除（`msl/msl_requests.py:70-71`）。
- NETFLIXID 路徑不會使用這些 token。可以不實作。

### 7.3 其他方案（本專案不實作）

| 方案 | 形狀 | 用途 | 引用 |
|---|---|---|---|
| `USER_ID_TOKEN` | headerdata 頂層 `"useridtoken": {...}` | **[Android]** L3 預設 | `msl/msl_request_builder.py:135-152` |
| `SWITCH_PROFILE` | `userauthdata: {"scheme": "SWITCH_PROFILE", "authdata": {"useridtoken": {...}, "profileguid": "<guid>"}}` | **[Android]** 換非 owner profile | `msl/msl_request_builder.py:140-150` |
| `EMAIL_PASSWORD` | `userauthdata: {"scheme": "EMAIL_PASSWORD", "authdata": {"email", "password"}}` | 取 owner token（logblob） | `msl/msl_request_builder.py:153-163`、`msl/msl_requests.py:75-89` |

本專案不處理密碼，所以不用 `EMAIL_PASSWORD`，也就不需要 logblob 流程。

---

## 8. Manifest 請求（licensedManifest，預設 v2）

設定 `msl_manifest_version` 預設為 `default`，對應 `_build_manifest_v2`（`resources/settings.xml:1203-1214`、`msl/msl_handler.py:174-180`）。

### 8.1 端點

```
POST https://www.netflix.com/msl/playapi/cadmium/licensedmanifest/1
     ?reqAttempt=1&reqName=prefetch%2FlicensedManifest&clienttype=akira&...
```

Request data（`msl/msl_handler.py:318-319`）：`url` = `"licensedManifest"`（沒有前導 `/`），`echo` = `""`。

### 8.2 params

`msl/msl_handler.py:248-316`。照抄附加元件送出的完整物件：

```json
{
  "type": "standard",
  "manifestVersion": "v2",
  "viewableId": <整數 id>,
  "profiles": [ ...見 8.3... ],
  "flavor": "PRE_FETCH",
  "drmType": "widevine",
  "drmVersion": 25,
  "usePsshBox": true,
  "isBranching": false,
  "useHttpsStreams": true,
  "supportsUnequalizedDownloadables": true,
  "imageSubtitleHeight": 1080,
  "uiVersion": "<ui_version>",
  "uiPlatform": "SHAKTI",
  "clientVersion": "<client_version>",
  "platform": "<browser_info_version>",
  "osVersion": "<browser_info_os_version>",
  "osName": "<browser_info_os_name>",
  "supportsPreReleasePin": true,
  "supportsWatermark": true,
  "showAllSubDubTracks": false,
  "videoOutputInfo": [{
    "type": "DigitalVideoOutputDescriptor",
    "outputType": "unknown",
    "supportedHdcpVersions": [],
    "isHdcpEngaged": false
  }],
  "titleSpecificData": {"<viewableId 字串>": {"unletterboxed": true}},
  "preferAssistiveAudio": false,
  "isUIAutoPlay": false,
  "isNonMember": false,
  "desiredVmaf": "plus_lts",
  "desiredSegmentVmaf": "plus_lts",
  "requestSegmentVmaf": false,
  "supportsPartialHydration": false,
  "contentPlaygraph": ["start"],
  "supportsAdBreakHydration": true,
  "liveMetadataFormat": "INDEXED_SEGMENT_TEMPLATE",
  "useBetterTextUrls": true,
  "profileGroups": [{"name": "default", "profiles": [ ...同 profiles... ]}],
  "challenge": "<CDM challenge，標準 base64>",
  "challenges": {
    "default": [{
      "drmSessionId": "<CDM session id；缺少時用字串 \"session\">",
      "clientTime": <Unix 秒，整數>,
      "challengeBase64": "<同 challenge>",
      "xid": "<xid>"
    }]
  },
  "licenseType": "standard"
}
```

欄位說明：

- `viewableId`：整數（`resources/lib/services/http_server.py:85`）。見第 11 節。
- `supportedHdcpVersions` / `isHdcpEngaged`：HDCP 等級 >= 2.2 時是 `["2.2"]` / `true`，否則 `[]` / `false`（`msl/msl_handler.py:146-157`）。Linux L3 沒有 HDCP 資訊，所以是空陣列。
- `xid`：`str(time.time_ns())[:18]`，18 位數字字串（`msl/msl_handler.py:168`）。之後同一次播放的 license、release、event 都用同一個 xid（`:183-184`）。
- `xid` 的位置：Linux 放在 `challenges.default[0].xid`。其他平台放在頂層 `params.xid`（`msl/msl_handler.py:311-316`）。註解說 2022-10-30 起，Linux 如果不這樣放，ISA 會報「License update not successful (no keys)」。**[不確定]** 這是伺服器依平台的要求，還是只跟 ISA 的 license 流程有關。本專案的 UA 與 `osName` 是 Linux，建議照 Linux 寫法。
- `licenseType`：
  - `standard`：manifest 回應**不含** license 資料，要另外送 license 請求。附加元件目前用這個值（`msl/msl_handler.py:304-309`）。
  - `limited`：回應含 license，但可能還要第二次 license 請求。註解說 Linux 上用 `limited` 會讓 ISA 報「no keys」。
- `flavor`：`PRE_FETCH`。註解列出另一個值 `STANDARD`（`:254`）。

### 8.3 Profiles

`msl/profiles.py:13-106`。順序：`base` + `h264` + `h264_prk_qc` + 字幕 + 依設定附加。

固定部分（一律送）：

```
音訊:    heaac-2-dash, heaac-2hq-dash
未知:    BIF240, BIF320
H.264:   playready-h264mpl30-dash, playready-h264mpl31-dash, playready-h264mpl40-dash,
         playready-h264hpl22-dash, playready-h264hpl30-dash, playready-h264hpl31-dash,
         playready-h264hpl40-dash
H.264 QC: h264mpl30-dash-playready-prk-qc, h264mpl31-dash-playready-prk-qc,
         h264mpl40-dash-playready-prk-qc
字幕:    webvtt-lssdh-ios8   （設定 disable_webvtt_subtitle 為真時改成 simplesdh）
```

H.264 profile 名稱含 `playready`，但附加元件用 Widevine 請求它們。這是 Netflix 的命名，不是錯誤。

依設定附加（Linux 全新安裝時，設定精靈開啟 VP9 profile 0，關閉 VP9.2、HEVC、AV1）（`resources/lib/config_wizard.py:78-105`）：

| 設定 | 字串 |
|---|---|
| VP9 profile 0（`enable_vp9_profiles`） | `vp9-profile0-L21-dash-cenc`、`vp9-profile0-L30-dash-cenc`、`vp9-profile0-L31-dash-cenc`、`vp9-profile0-L40-dash-cenc` |
| VP9 profile 2（另需 `enable_vp9.2_profiles`） | `vp9-profile2-L30-dash-cenc-prk`、`-L31-`、`-L40-`、`-L50-`、`-L51-`（同樣的尾段） |
| Dolby（`enable_dolby_sound`，預設真） | `ddplus-2.0-dash`、`ddplus-5.1-dash`、`ddplus-5.1hq-dash`、`ddplus-atmos-dash` |
| AV1（`enable_av1_profiles`） | `av1-main-L20-dash-cbcs-prk`、`L21`、`L30`、`L31`、`L40`、`L41`、`L50`、`L51`（各一個） |
| HEVC / HDR / DV | 本專案的 CDM 不支援 HEVC，不送 |

字串產生規則：`base + level + tail`，level 在外層迴圈之內（`msl/profiles.py:35-38`）。例如 AV1 是 `av1-main-` + `L20-` + `dash-cbcs-prk`。

AV1 用 `cbcs` 加密模式，其他是 `cenc`（`msl/converter.py:165`）。CDM 的 decrypt 要支援兩種模式。

`ddplus-*` 是 E-AC-3。如果解碼端不支援，不要送。

### 8.4 回應欄位

`result` 是 manifest 物件。附加元件讀的欄位（`msl/msl_handler.py:126-205`、`msl/converter.py`）：

頂層：

| 欄位 | 說明 |
|---|---|
| `movieId` | 數值 id |
| `duration` | 毫秒 |
| `expiration` | 毫秒（Unix）。manifest 快取到這個時間 |
| `streamingType` | 不是 `VOD` 就拒絕（直播不支援） |
| `links.license.href` | license 請求的 request data `url` |
| `links.events.href` | event 請求的 request data `url` |
| `adverts.adBreaks` | 廣告方案才有 |
| `auxiliaryManifests[]` | 其中 `isAd == true` 的是廣告 manifest，結構與主 manifest 相同 |

`video_tracks[]`：

| 欄位 | 說明 |
|---|---|
| `hasDrmStreams` | 是否加密（只看 `video_tracks[0]`） |
| `drmHeader.bytes` | **PSSH**，標準 base64（完整 PSSH box）。用來建立 CDM session |
| `drmHeader.keyId` | 預設 KID，標準 base64，16 位元組 |
| `profile` | track 的 profile 字串 |
| `maxHeight`、`maxCroppedHeight` | 算黑邊裁切比例 |
| `license` | 只在 `licenseType` 為 `limited` 時出現：`{drmSessionId, licenseResponseBase64, links.releaseLicense.href}` |
| `new_track_id` | event 用 |
| `streams[]` | 見下 |

`video_tracks[].streams[]`：

| 欄位 | 說明 |
|---|---|
| `downloadable_id` | 串流 id |
| `content_profile` | 例如 `vp9-profile0-L31-dash-cenc` |
| `res_w`、`res_h` | 解析度 |
| `bitrate` | kbps（附加元件乘 1024 當 bandwidth） |
| `framerate_value`、`framerate_scale` | 影格率分子、分母 |
| `isDrm` | 是否加密。附加元件只取 `isDrm == hasDrmStreams` 的串流 |
| `urls[].url` | CDN 的完整 URL。陣列順序就是 CDN 優先順序 |
| `sidx.offset`、`sidx.size` | 位元組偏移。init segment = `0 .. sidx.offset-1`；sidx = `sidx.offset .. sidx.offset+sidx.size`（附加元件寫成包含結尾的範圍） |

`audio_tracks[]`：`id`、`language`、`channels`（`"2.0"`、`"5.1"` 等）、`trackType`（`ASSISTIVE` = 口述影像）、`isNative`、`profile`、`hasDrmStreams`、`new_track_id`、`streams[]`（`downloadable_id`、`content_profile`、`bitrate`、`channels`、`urls[].url`、`sidx`、`isDrm`）。附加元件註解說部分音訊串流沒有加密（`msl/converter.py:300-302`）。

`timedtexttracks[]`：`isNoneTrack`（「關閉字幕」的假 track，略過）、`language`、`trackType`、`isForcedNarrative`、`downloadableIds`（`{profile: id}`）、`ttDownloadables`（`{profile: {...}}`）、`new_track_id`。字幕 URL：`ttDownloadables[profile].urls[].url`（`useBetterTextUrls: true` 時）。舊格式是 `downloadUrls` 物件的值（`msl/converter.py:357-361`）。字幕不加密。

---

## 9. License 請求

### 9.1 Challenge 從哪裡來（附加元件流程）

附加元件的順序（非 Android）：

1. 播放前，用固定 PSSH 預先初始化 CDM（ISA `pre_init_data`）（`resources/lib/navigation/player.py:43`、`:126-129`）：
   - PSSH：`AAAANHBzc2gAAAAA7e+LqXnWSs6jyCfc1R0h7QAAABQIARIQAAAAAAPSZ0kAAAAAAAAAAA==`
   - KID：`AAAAAAPSZ0kAAAAAAAAAAA==`（hex `0000000003d267490000000000000000`）
   - 這是 Widevine system ID `edef8ba9-79d6-4ace-a3c8-27dcd51d21ed` 的 v0 PSSH，內容是 `08 01 12 10 <KID>`。
2. CDM 用這個 PSSH 產生 license challenge 與 session id。ISA 以 HTTP 標頭 `challengeB64`（URL 編碼過的 base64）與 `sessionId` 交給附加元件（`resources/lib/services/http_server.py:86-87`）。
3. challenge 與 session id 放進 manifest 請求（8.2）。註解說這樣才能拿到 1080p（`msl/msl_handler.py:169-173`）。
4. 收到 manifest 後，ISA 用**同一個 CDM session** 送 license 請求，資料格式 `b{SSM}!b{SID}`：challenge base64 + `!` + base64(session id)（`resources/lib/navigation/player.py:140`、`:154`）。
5. 附加元件把它拆開，送到 license 端點（9.2）。

CDM 還要先設定 Netflix 的 Widevine service certificate（privacy mode）。憑證在 `resources/lib/navigation/player.py:27-41`（`INPUTSTREAM_SERVER_CERTIFICATE`，標準 base64）。**[不確定]** 是否必要。依一般認知，Chrome 中 Netflix 的播放器會設定它。

**[不確定]** 對 Rust 播放器的含意：

- 預先初始化的固定 PSSH 只是為了在 manifest 之前產生 challenge。另一種做法是先用 manifest 的 `drmHeader.bytes` 產生 challenge，但那樣 manifest 請求中就沒有 challenge。附加元件的註解表示沒有 challenge 時解析度較低。
- 附加元件確定的事只有：非 Android 平台在 manifest 中帶 challenge 與 sid，license 請求用同一個 CDM session 的 challenge。第二個 challenge 是 CDM 依哪個 PSSH 產生的，由 ISA 決定，原始碼沒有寫。
- 移植時建議照做：固定 PSSH → challenge → manifest → 同 session 再產生 challenge → license。如果 CDM 拒絕對同一 session 產生第二次請求，再改用 manifest 的 PSSH 開新 session，並把那個 session id 用在 license 請求。

### 9.2 請求

```
POST https://www.netflix.com/nq/msl_v1/cadmium/pbo_licenses/%5E1.0.0/router
     ?reqAttempt=1&reqName=license&clienttype=akira&...
```

`msl/msl_handler.py:331-352`。Request data：

- `url` = manifest 的 `links.license.href`（原樣，一個路徑字串）
- `echo` = `"drmSessionId"`
- `params` 是**陣列**，含一個物件：

```json
[{
  "drmSessionId": "<CDM session id 明文字串>",
  "clientTime": <Unix 秒，整數>,
  "challengeBase64": "<CDM license challenge，標準 base64>",
  "xid": "<manifest 請求用的 xid>",
  "clientVersion": "<client_version>",
  "platform": "<browser_info_version>",
  "osVersion": "<browser_info_os_version>",
  "osName": "<browser_info_os_name>"
}]
```

`drmSessionId` 是 session id 解碼後的明文（附加元件把 ISA 給的 base64 解碼，`msl/msl_handler.py:333-334`）。

### 9.3 回應

`result` 是陣列：

- `result[0].licenseResponseBase64`：標準 base64。解碼後就是 Widevine license 訊息，直接交給 CDM `UpdateSession`（`msl/msl_handler.py:372`）。
- `result[0].links.releaseLicense.href`：release 用（`:365-371`）。

### 9.4 Release

播放結束時送（`msl/msl_handler.py:380-406`）：

```
POST <license 端點>?reqAttempt=1&reqName=release%2Flicense&...
```

Request data：`url` = `"/bundle"`，`echo` = `""`，`params`：

```json
[{
  "url": "<releaseLicense.href>",
  "params": {"drmSessionId": "<session id>", "xid": "<xid>"},
  "echo": "drmSessionId"
}]
```

---

## 10. 播放事件（選用）

只在開啟「同步觀看進度」時送（`msl/msl_handler.py:75-82`）。播放本身不需要。

- 端點：`events`，`reqName=events/<type>`，type = `start`、`stop`、`keepAlive`、`engage`（`msl/msl_utils.py:43-47`）。
- Request data `url` = manifest 的 `links.events.href`。
- params 主要欄位：`event`、`xid`、`position`（毫秒）、`clientTime`（毫秒）、`sessionStartTime`、`videoTrackId`、`audioTrackId`、`timedTextTrackId`（用各 track 的 `new_track_id`）、`trackId`、`sessionId`、`appId`、`playTimes`（`{total, audio:[{downloadableId, duration}], video:[...], text:[]}`）、`sessionParams`（`msl/events_handler.py:163-193`、`msl/msl_utils.py:93-113`）。

POC 階段不實作。

---

## 11. viewableId 與 /watch URL

- 附加元件**不解析** `netflix.com/watch/<id>` URL。它從自己的目錄 API 取得 id。
- 送進 manifest 的 `viewableId` 是 `VideoId.value`：第一個非空的 id，順序是 `videoid`、`supplementalid`、`movieid`、`episodeid`、`seasonid`、`tvshowid`（`common/videoid.py:98-100`、`:242-246`、`:267-274`）。電影送電影 id，影集送**單集** id，預告片送 supplemental id。
- 轉成整數後送出（`resources/lib/services/http_server.py:85`）。
- **[不確定]** `/watch/<id>` 中的 id 就是可播放的電影 id 或單集 id，可以直接當 `viewableId`。這與網站行為一致，但附加元件的原始碼沒有證明。影集頁（`/title/<id>`）的 id 是 show id，不能直接播放。

---

## 12. 寫死的值總表

| 值 | 位置 |
|---|---|
| UA `Chrome/108.0.0.0`、`(X11; Linux x86_64)` | `common/device_utils.py:141-160` |
| `clienttype=akira`、`browsername=chrome` | `msl/msl_utils.py:231-233` |
| `client_version` 備用值 `6.0049.787.911` | `utils/website.py:103` |
| `uiPlatform: SHAKTI` | `msl/msl_handler.py:263` |
| `drmType: widevine`、`drmVersion: 25` | `msl/msl_handler.py:255-256` |
| `desiredVmaf` / `desiredSegmentVmaf: plus_lts` | `msl/msl_handler.py:285-286` |
| request data `version: 2` | `msl/msl_request_builder.py:46` |
| `keypairid: rsaKeypairId`、`mechanism: JWK_RSA`、`scheme: ASYMMETRIC_WRAPPED` | `msl/default_crypto.py:62-66` |
| entity auth `scheme: NONE` | `msl/msl_request_builder.py:65-67` |
| 信封 `sha256: "AA=="` | `msl/default_crypto.py:85` |
| 預先初始化 PSSH/KID | `resources/lib/navigation/player.py:43` |
| Widevine service certificate | `resources/lib/navigation/player.py:27-41` |
| ESN 輪替間隔 72000 秒 | `utils/esn.py:73` |
| HTTP 逾時 4 秒、最多 3 次 | `msl/msl_requests.py:209`、`:215` |

附加元件註解中的已知要求：

- 非 Android 平台的 manifest 請求要帶 license challenge 與 session id，才能拿到 1080p（`msl/msl_handler.py:169-173`）。
- Linux 的 `xid` 要放在 `challenges.default[0]` 中（`msl/msl_handler.py:311-314`）。
- `licenseType` 用 `standard`（`msl/msl_handler.py:304-309`）。
- 同一個 ESN 用超過約 20 小時，Netflix 會把解析度降到 540p（`utils/esn.py:63-66`）。
- 同一次播放的所有 MSL 請求用同一個 xid（`msl/msl_handler.py:183`）。

---

## 13. 端到端流程（Rust 版）

1. 讀 cookie 檔，取得 `NetflixId`、`SecureNetflixId`（另含 `nfvdid` 時一起帶）。
2. 帶 cookie 與 UA，`GET https://www.netflix.com/browse`。解析 reactContext，取得第 1 節的值。如果 `membershipStatus` 不是 `CURRENT_MEMBER`，停止（`utils/website.py:111-128`）。
3. 決定 ESN（第 3 節）。
4. 如果沒有有效的 mastertoken，或 ESN 變了，做 handshake（第 4 節）。
5. 在 CDM 設定 service certificate。用固定 PSSH 建立 session，取得 challenge 與 session id。
6. 產生 xid。送 manifest 請求（第 8 節）。
7. 從 manifest 選 video/audio stream，取得 `drmHeader`、`links.license.href`。
8. 取得 license challenge，送 license 請求（第 9 節）。把 `licenseResponseBase64` 解碼後交給 CDM。
9. 下載 init segment 與片段，交給 demux 與 CDM decrypt。
10. 播放結束時送 release（9.4）。
