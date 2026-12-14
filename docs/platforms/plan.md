# 全原生 player（多平台）技術規畫

- 來源：使用者需求（coordinator 轉達，2026-12-14）。平台：iOS、Android、Android TV／Google TV、Fire TV、Apple TV（tvOS）、Samsung Tizen、LG webOS、Roku、Windows、macOS、Linux。
- 本文件是 lead 的技術規畫。需求由 sa 寫，排序由 pm 決定（roadmap）。
- 每個平台開發前，先做研究任務 `X0-<平台 id>`。本文件的判斷都要由研究確認。

## 1. 架構

| 層 | 內容 | 平台 |
|---|---|---|
| 共用核心（Rust crate） | catalog、MSL、多來源（TD-MULTISRC）、設定檔、字幕解析、播放進度回報、license 請求的組裝與解析 | 能執行 Rust 的平台：Linux、Windows、macOS、Android、iOS、tvOS |
| 播放 | 依 DRM 類型分 3 種（第 2 節） | 各平台 |
| UI | 各平台原生 UI | 各平台 |
| 網頁型 TV | Tizen、webOS 用網頁技術。共用核心編成 WASM，或只把目錄與 license 的邏輯移到 JavaScript。由研究決定。 | Tizen、webOS |
| Roku | BrightScript 不能執行 Rust。要另寫一份。 | Roku |

- 共用核心先整理成不依賴 eframe、wgpu、cpal 的 crate，再用 FFI（Android 用 JNI，Apple 用 C ABI）接到各平台。這一步列為技術債任務 `TD-CORE-SPLIT`，在第 1 個非 Linux 平台開發前做。

## 2. DRM 的 3 種路徑

| 路徑 | 平台 | 做法 | 解碼後的畫面 |
|---|---|---|---|
| A. Widevine CDM 函式庫 | Linux（現況）、Windows、macOS | 沿用現有的 CDM 介接，`DecryptAndDecodeFrame` | 在本程序記憶體中 |
| B. 平台 DRM 與受保護的播放管線 | Android 系列：MediaDrm＋MediaCodec（MediaCrypto）或 Media3。Windows 另可用 PlayReady（Media Foundation）。Apple 系列：FairPlay（AVContentKeySession＋AVPlayer）。 | 解密與解碼都在平台的受保護管線中 | 不回到本程序，由平台直接顯示 |
| C. 網頁 EME | Tizen、webOS | 瀏覽器的 EME 與 `<video>` | 由平台顯示 |
| （Roku） | Roku | Roku 播放器 | 由平台顯示 |

## 3. 硬界線在各路徑的意思

- 不取出、不印出、不儲存金鑰。所有路徑相同。
- 路徑 A：照現有規則，影片只走 `DecryptAndDecodeFrame`。
- 路徑 B、C：只用平台的受保護播放管線。**不使用會把解密後的樣本交回程式的 API**，例如 Android `MediaDrm.CryptoSession` 的解密函式。解密後的資料不經過本程序，比路徑 A 更嚴格，也達到「畫面不離開受控範圍」這個目的。
- 不繞過 license 規則。服務只發 license 給特定裝置或特定安全等級時，照服務的規則，不偽造裝置資訊、不偽造安全等級或簽章。
- 不偽造官方 App 的身分（App id、簽章、憑證）。
- 介面不放服務的商標。沒有加密的內容照 lead 決定 54。

## 4. 主要風險（每個平台的研究都要先查）

1. **license 伺服器是否接受非官方用戶端。** 例如 Windows 與 macOS 的 Widevine 可能要求 VMP（Verified Media Path）簽章。Linux 沒有這個要求。服務拒絕時，該平台判定不可行，不嘗試繞過。
2. **FairPlay 需要服務的 FPS 憑證。** 只有服務本身有。Apple 系列可能完全不可行。
3. **CDM 與 DRM 的取得。** 路徑 A 的 CDM 函式庫從哪裡來、授權是否允許。
4. **商店上架。** 商店很可能拒絕非官方 App，只能側載。各平台的側載方式與限制。
5. **安全等級與解析度。** 例如 Android Widevine L1 與 L3、Windows 硬體 DRM 的解析度上限。
6. **實測裝置。** 使用者有哪些裝置。沒有裝置的平台，研究可以做，開發不派（照多服務 roadmap 的規則：不能實測只能判 Redo）。

## 5. 研究任務 `X0-<平台 id>`（研究範本）

本節就是平台研究的範本。每個 `X0-<平台 id>` 的文件放 `docs/platforms/<平台 id>/research.md`，照下列 8 項分節。

只讀公開文件與開源程式，不送請求到服務，不用帳號。每項寫出結論（可行、有條件可行、不可行、要實測）與來源。

1. DRM 路徑（第 2 節）與可用的 API。
2. license 伺服器對這個平台的非官方用戶端的要求（VMP、裝置認證、安全等級）。
3. CDM 或 DRM 元件的取得方式與授權。
4. 最高解析度與條件。
5. 共用核心的接法（FFI、WASM 或重寫）與建置工具。能不能在 Linux 上建置（例如 iOS 用 xtool，見 `~/.claude/skills/xtool`）。
6. 安裝方式：商店政策與側載。
7. 播放進度回報、字幕、音軌在該平台播放器上的做法。
8. 結論與建議的任務拆分。

- 平台 id：`android`、`androidtv`（含 Google TV）、`firetv`、`ios`、`tvos`、`tizen`、`webos`、`roku`、`windows`、`macos`。Linux 是現況，不另做研究。
- pm 登錄了 `X0-android`、`X0-androidtv`、`X0-firetv`、`X0-ios`、`X0-tvos` 5 個任務。Android 系列 3 個、Apple 系列 2 個，各組的 DRM 路徑相同。
- 同一組中，後派的任務只寫差異。相同的內容引用先完成的研究文件。

## 6. 排程

- 研究名額（pm 決定，2026-12-14）：研究任務最多同時 2 個，服務研究 `R-*` 1 個，平台研究 `X0-*` 1 個。兩者不共用名額，各自依自己的 roadmap 排序。v0.3.0、v0.4.0 有可以派的開發任務時，開發任務優先，研究只用剩下的名額。swe 同時最多 3 個的上限不變。
- 平台順序（使用者決定，2026-12-14）：Linux 第一，其他 9 個平台依市佔率由高到低。目前的順序是 Android、iOS、Windows、Android TV／Google TV、Fire TV、Tizen、macOS、webOS、Roku、tvOS。數字與來源見 `docs/platforms/roadmap.md` 第 3 節，pm 維護。
- v0.3.0、v0.4.0 的任務優先。
- `TD-CORE-SPLIT` 在第 1 個平台研究判定可行之後才派。

## 7. 待決定

- 平台排序、研究名額、Roku 的順序都已決定，見第 6 節與 `docs/platforms/roadmap.md`。Roku 照市佔率排，不另外排最後。
