omniplay Windows 版

這個 zip 只有 2 個檔：omniplay.exe 和 README.txt。
Windows 版還不能登入，也不能播放加密內容。

一、解壓縮
1. 在 zip 檔按右鍵，選「全部解壓縮」。
2. 選一個自己的資料夾，例如 C:\Users\<你的名稱>\omniplay。
3. 按「解壓縮」。

二、啟動
方法 1：雙擊 omniplay.exe。
方法 2：開 PowerShell，進到解壓縮的資料夾，執行：
    .\omniplay.exe browse --fake .\demo
先執行 .\omniplay.exe --version，確認印出版號與 commit 前 8 碼。

已知的限制：omniplay.exe 是視窗程式，PowerShell 不等它結束，提示字元會先出現，
訊息印在提示字元之後。要等它結束就用 Start-Process -Wait，例如：
    Start-Process -Wait -NoNewWindow .\omniplay.exe -ArgumentList '--version'

沒有命令列時（例如雙擊），訊息寫到 %LOCALAPPDATA%\omniplay\logs\omniplay.log。
每次啟動都覆寫這個檔。

三、SmartScreen 警告
這個檔案沒有簽章，第 1 次執行時 Windows 會顯示「Windows 已保護您的電腦」。
1. 按警告視窗的「其他資訊」。
2. 按「仍要執行」。
這只確認這 1 個檔案。不要關閉 SmartScreen、Smart App Control 或 Defender。

四、資料夾位置
設定與登入資料：%APPDATA%\omniplay
播放器資料：%LOCALAPPDATA%\omniplay
片單與海報快取：%LOCALAPPDATA%\omniplay
假資料模式：%APPDATA%\omniplay\fake 與 %LOCALAPPDATA%\omniplay\fake

五、注意
- 只裝在自己的電腦。不要公開散布。
- 要移除時，刪除解壓縮的資料夾與上面的資料夾。
GitHub 上的完整安裝說明：https://github.com/omniplay-player/omniplay/blob/main/docs/platforms/windows/install.md
