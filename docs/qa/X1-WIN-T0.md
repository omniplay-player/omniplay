# qa 報告：X1-WIN-T0（winni 支援的 DRM）

- **依據：** lead 決定 124。項目見 `docs/platforms/windows/research.md` 9.2 節 T0。
- **日期：** 2026-12-19
- **方式：** 從 qa 的 Linux 主機執行 `ssh winni`，用 PowerShell 的唯讀指令查詢。
  - 指令經 `powershell -NoProfile -EncodedCommand` 送出。
  - 沒有安裝，沒有改設定，沒有開視窗。
  - 沒有啟動瀏覽器，也沒有操作 winni 使用者的桌面。
  - 沒有用帳號與租約。
- **狀態：** qa 的部分已完成。使用者的部分：Edge 的結果已收到（2026-12-21），Chrome 的結果還沒有回覆，收到後補在「使用者的部分」一節。

## qa 的部分

### 1. Windows 版本與組建號

| 項目 | 值 | 來源 |
|---|---|---|
| 版本 | Windows 11 Home | `Win32_OperatingSystem.Caption` |
| `Version` | 10.0.26300 | `Win32_OperatingSystem` |
| 組建號 | 26300.10253 | 登錄 `CurrentBuild` 與 `UBR` |
| 功能更新 | 26H2 | 登錄 `DisplayVersion` |
| 架構 | 64 位元 | `Win32_OperatingSystem.OSArchitecture` |

- 符合 9.1 節的條件「Windows 11 x64（21H2 以上）」。

### 2. GPU 與驅動

| 項目 | 值 |
|---|---|
| GPU | Intel(R) Arc(TM) Graphics |
| 驅動版本 | 32.0.101.8864 |
| 驅動日期 | 2026-07-17 |
| GPU 的數目 | 1 |

- 這台電腦有沒有 PlayReady SL3000，要看使用者在 Edge 開支援頁的結果（`com.microsoft.playready.recommendation.3000`）。qa 的唯讀指令無法判斷。

### 3. 影片擴充功能

| 套件 | 版本 |
|---|---|
| `Microsoft.HEVCVideoExtensionFirstParty` | 2.4.150.0 |
| `Microsoft.VP9VideoExtensions` | 1.2.48.0 |
| `Microsoft.AV1VideoExtension` | 2.0.35.0 |

- `Get-AppxPackage *HEVC*` 只有 1 個套件。
- VP9 與 AV1 不在 lead 的清單，qa 另外查詢。只記套件名稱與版本。

### 4. 瀏覽器版本

- 讀執行檔的檔案版本（`VersionInfo.FileVersion`），沒有啟動瀏覽器。

| 瀏覽器 | 版本 | 安裝位置 |
|---|---|---|
| Edge | 159.0.4402.55 | `Program Files (x86)\Microsoft\Edge\Application` |
| Chrome | 159.0.8154.58 | `Program Files\Google\Chrome\Application` |

- 使用者資料夾下沒有另一份 Chrome。

## 使用者的部分

- 使用者在 winni 的 Edge 與 Chrome 開 Shaka Player v5.3.9 的 `support.html`，貼上輸出。lead 轉來後，qa 填入。
- Edge：2026-12-21 收到（另一個 session 轉來，`x1-win-t0-edge.md`）。UA 是 `Edg/159.0.0.0`，Windows NT 10.0 x64。
- Chrome：待回覆。

### key system

| key system | Edge | Chrome |
|---|---|---|
| `com.microsoft.playready.recommendation` | 支援。只有 cenc。video 與 audio 的 robustness 是 150、2000。minHdcp 1.0。persistentState false | 待回覆 |
| `com.microsoft.playready.recommendation.3000` | null（沒有 SL3000） | 待回覆 |
| `com.microsoft.playready.recommendation.3000.clearlead` | null | 待回覆 |
| `com.microsoft.playready.hardware` | null | 待回覆 |
| `com.microsoft.playready` | 支援。cenc。robustness 空白 | 待回覆 |
| `com.widevine.alpha` | 支援。cenc 與 cbcs。video 是 `SW_SECURE_CRYPTO`、`SW_SECURE_DECODE`，audio 是 `SW_SECURE_CRYPTO`。minHdcp 1.0 | 待回覆 |

### 編碼（Edge）

| 編碼 | 結果 |
|---|---|
| HEVC（`hev1`、`hvc1`） | 全部 false |
| Dolby Vision（`dvh1`） | false |
| AV1（含 10-bit）、`dav1` | true |
| VP9（webm） | true |
| `ac-3`、`ec-3` | true |
| `ac-4` | false |
| `hardwareResolution` | null |

### qa 的對照

- PlayReady 只有 robustness 150 與 2000（SL2000，軟體）。SL3000 的 3 個 key system 都是 null。第 2 節的 GPU（Intel Arc）沒有讓 Edge 提供 SL3000。
- HEVC 全部 false，但第 3 節查到 `Microsoft.HEVCVideoExtensionFirstParty` 2.4.150.0 已安裝。所以 false 不是因為沒裝擴充功能。**[不確定]** 原因。qa 沒有查。
- lead 的初步判讀寫「還缺 Windows 版本與 GPU 型號」。這 2 項已在第 1、2 節（Windows 11 Home 26H2，組建號 26300.10253，Intel Arc，驅動 32.0.101.8864）。

## 原始資料

- qa scratchpad 的 `wt0.ps1`（本機，沒有 commit）。輸出沒有存檔。
