# qa 報告：X1-WIN-T0（winni 支援的 DRM）

- **依據：** lead 決定 124。項目見 `docs/platforms/windows/research.md` 9.2 節 T0。
- **日期：** 2026-12-19
- **方式：** 從 qa 的 Linux 主機執行 `ssh winni`，用 PowerShell 的唯讀指令查詢。
  - 指令經 `powershell -NoProfile -EncodedCommand` 送出。
  - 沒有安裝，沒有改設定，沒有開視窗。
  - 沒有啟動瀏覽器，也沒有操作 winni 使用者的桌面。
  - 沒有用帳號與租約。
- **狀態：** 全部完成（2026-12-21）。使用者手動開 Edge 的結果，與另一個 session 用暫時 profile 開 Chrome、Edge 的結果，都在「使用者的部分」一節。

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

結果有 2 種來源，都是 Shaka Player v5.3.9 的 `support.html`。lead 轉來後，qa 填入。

| 來源 | 瀏覽器 | profile | 方式 |
|---|---|---|---|
| 手動 | Edge | 使用者自己的 | 使用者在 winni 的 Edge 開支援頁，貼上輸出（`x1-win-t0-edge.md`）。UA 是 `Edg/159.0.0.0`，Windows NT 10.0 x64 |
| 暫時 profile | Chrome 159.0.8154.58、Edge 159.0.4402.55 | 暫時的 | 使用者授權另一個 session `ssh winni`。在使用者的互動工作階段（`schtasks /it`）開無頭瀏覽器，用 CDP 讀輸出。沒有動使用者的 profile。暫存檔與排程已清除（`x1-win-t0-ssh.md`） |

- 暫時 profile 那次也記了 CPU：Intel Core Ultra 7 155H。螢幕 1920×1080。其他環境和第 1、2、4 節相同。
- 登錄的 `ProductName` 寫 Windows 10 Home。依組建號 26300 是 Windows 11（第 1 節用 `Win32_OperatingSystem.Caption`，是 Windows 11 Home）。
- 原始輸出在另一個 session，本報告只記轉來的摘要。

### key system

| key system | Edge（手動） | Edge（暫時 profile） | Chrome（暫時 profile） |
|---|---|---|---|
| `com.microsoft.playready.recommendation` | 支援。只有 cenc。video 與 audio 的 robustness 是 150、2000。minHdcp 1.0。persistentState false | 支援。video robustness 150、2000、3000，audio 150、2000。persistentState true | null |
| `com.microsoft.playready.recommendation.3000` | null | 支援 | 支援（cenc、cbcs） |
| `com.microsoft.playready.recommendation.3000.clearlead` | null | 轉來的摘要沒有寫 | 轉來的摘要沒有寫 |
| `com.microsoft.playready.hardware` | null | 支援 | null |
| `com.microsoft.playready` | 支援。cenc。robustness 空白 | 支援 | null |
| `com.widevine.alpha` | 支援。cenc 與 cbcs。video 是 `SW_SECURE_CRYPTO`、`SW_SECURE_DECODE`，audio 是 `SW_SECURE_CRYPTO`。minHdcp 1.0 | 只有軟體（SW） | `SW_SECURE_CRYPTO`、`SW_SECURE_DECODE` |

### 編碼

| 編碼 | Edge（手動） | Edge（暫時 profile） | Chrome（暫時 profile） |
|---|---|---|---|
| HEVC | 全部 false（`hev1`、`hvc1`） | false | true（含 HDR10 Main10） |
| Dolby Vision | false（`dvh1`） | 轉來的摘要沒有寫 | false |
| AV1 | true（含 10-bit）。`dav1` true | true | true |
| VP9（webm） | true | 轉來的摘要沒有寫 | 轉來的摘要沒有寫 |
| `ac-3`、`ec-3` | true | 轉來的摘要沒有寫 | 轉來的摘要沒有寫 |
| `ac-4` | false | 轉來的摘要沒有寫 | 轉來的摘要沒有寫 |
| `hardwareResolution` | null | 轉來的摘要沒有寫 | 轉來的摘要沒有寫 |

### qa 的對照

- **SL3000：** 暫時 profile 的 Edge 與 Chrome 都有 `recommendation.3000`。Edge 的 video robustness 也有 3000。所以 winni 的硬體（Intel Arc）支援 PlayReady SL3000。
- **手動 Edge 的差異：** 手動那次 SL3000 的 key system 都是 null，robustness 只有 150 與 2000。**[不確定]** 原因。可能是使用者 profile 的設定（硬體加速、硬體 DRM 關閉），或當時的狀態。qa 沒有查。
- **HEVC：** Chrome 是 true，2 次 Edge 都是 false。第 3 節查到 `Microsoft.HEVCVideoExtensionFirstParty` 2.4.150.0 已安裝。所以 Edge 的 false 不是因為沒裝擴充功能。**[不確定]** Edge 的原因。
- lead 的判讀（`x1-win-t0-ssh.md`）：路徑 B（Media Foundation 加 PlayReady）的前提成立。X1-WIN-T1E 用使用者的 Edge 播 Netflix 前，先確認使用者 profile 的 `recommendation.3000` 是否可用。

## 原始資料

- qa scratchpad 的 `wt0.ps1`（本機，沒有 commit）。輸出沒有存檔。
