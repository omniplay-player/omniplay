# Windows 版安裝說明

本文件說明如何取得、啟動、更新與移除 omniplay 的 Windows 版。

## 目前的限制

- Windows 版只播放 Netflix。`browse` 用 Windows 的受保護播放路徑（Media Foundation 加 PlayReady，`mfbrowse::netflix`）播放，不用 Widevine CDM。
- `omniplay.exe` 只執行 `--version`、`--help`、`browse --fake <資料夾>`、`login netflix`、`test-<名稱>` 與 `mfprobe`。
- 其他指令（`login disney`、`login youtube`、`play`）印「此平台不支援」，結束碼 1。
- 沒有 `--fake` 的 `browse` 只加入 Netflix。Disney+ 與 YouTube 不加入。
- 要 Widevine CDM 的內容不能播放，也不會改用其他路徑。
- `nfpoc.exe` 的每個指令都印「此平台不支援」。
- 完整的指令表在 `docs/usage.md` 的「Windows 版」段落。

## 登入 Netflix

1. 在 Edge 開 `https://www.netflix.com` 並登入。
2. 按 F12，開「應用程式」分頁，選 Cookies 下的 `https://www.netflix.com`。
3. 在終端機執行 `omniplay.exe login netflix`。
4. 依提示貼上 `NetflixId`、`SecureNetflixId` 的值。`nfvdid` 可按 Enter 略過。輸入不會顯示。
5. 看到 `OK: cookies accepted by netflix.com` 即完成，結束碼 0。

登入資料存在 `%APPDATA%\omniplay\` 的 `cookies.json`。檔案靠使用者資料夾的預設權限保護。不要把它複製到其他地方。

## 取得檔案

Windows 版的 zip 只由 CI 打包。不要在自己的電腦上打包。

1. 從 GitHub Actions 取得 artifact：
   1. 登入 GitHub。下載 artifact 要登入。
   2. 開啟 `omniplay-player/omniplay` 的 Actions 頁面，選要用的 run。
   3. 在 Artifacts 區下載 `omniplay-windows-zip`。
   4. 解開下載的檔案，裡面是 omniplay 的 zip。
2. 0.20.0 起，正式版的 GitHub Release 附上 `omniplay-windows-<版號>.exe`、`omniplay-windows-<版號>.zip` 與 `SHA256SUMS`（X1-WIN-RELEASE-EXE）。也可以從 Release 下載。

## 解壓縮與第 1 次啟動

1. 在 zip 按右鍵，選「全部解壓縮」。
2. 選一個自己的資料夾，例如 `C:\Users\<你的名稱>\omniplay`。
3. 資料夾內有 `omniplay.exe` 與 `README.txt`。
4. 在資料夾內開 PowerShell。
5. 執行 `.\omniplay.exe --version`。
6. 確認印出 1 行 `omniplay <版號> (<commit 前 8 碼>)`，結束碼 0。
7. 用假資料開選片視窗：`.\omniplay.exe browse --fake .\demo`。

## SmartScreen 警告

`omniplay.exe` 沒有簽章。第 1 次執行時，Windows 可能顯示「Windows 已保護您的電腦」。

1. 按「其他資訊」。
2. 按「仍要執行」。

這只確認這 1 個檔案。不要關閉 SmartScreen、Smart App Control 或 Defender。

**[不確定]** Smart App Control 開啟時，是否擋下沒有簽章的 `.exe`。遇到擋下時，回報給開發者，並附上 Windows 版本與畫面訊息。

## 資料夾位置

Windows 版不用 `XDG_*` 與 `HOME`。

| 用途 | 資料夾 |
|---|---|
| 設定、登入資料（`settings.json`、`services.json`） | `%APPDATA%\omniplay` |
| 播放器資料 | `%LOCALAPPDATA%\omniplay` |
| 片單與海報快取（`catalog`、`posters`） | `%LOCALAPPDATA%\omniplay` |
| 假資料模式（`--fake`、`test-*`） | `%APPDATA%\omniplay\fake`、`%LOCALAPPDATA%\omniplay\fake` |

變數沒有設定或是空的時，改用 `%USERPROFILE%\AppData\Roaming` 與 `%USERPROFILE%\AppData\Local`。

## 更新

0.20.0 起有自動更新（X1-WIN-AUTOUPDATE，REQ-XPL-037～039）。有新版時，在首頁按 `U` 下載。步驟見 `docs/usage.md` 1.2 節「Windows 版的下載與自動更新」。

也可以手動更新：

1. 依「取得檔案」下載新版的 zip。
2. 解壓縮到新的資料夾。
3. 執行新資料夾內的 `omniplay.exe --version`，確認版號。
4. 刪除舊版的資料夾。

設定與快取在 `%APPDATA%\omniplay` 與 `%LOCALAPPDATA%\omniplay`，更新時保留。

## 移除

1. 刪除解壓縮的資料夾（內有 `omniplay.exe`）。
2. 刪除 `%APPDATA%\omniplay`。
3. 刪除 `%LOCALAPPDATA%\omniplay`。

omniplay 沒有安裝程式。
