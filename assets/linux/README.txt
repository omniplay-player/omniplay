omniplay Linux 版

這個 tar.gz 的主要檔案：omniplay、omniplay-ytbg（YouTube 輔助程式）、install.sh、README.txt。omniplay-ytbg 要和 omniplay 放在同一個資料夾。

一、適用的系統
這個執行檔在 Ubuntu 上建置，動態連結 Ubuntu 的 libav（libavcodec、libavutil、libswresample、libavfilter）和 ALSA。
Ubuntu 以外的發行版，libav 的版本可能不同，執行檔可能無法啟動。
這時請自己建置。步驟見 repo 的 docs/usage.md 第 1.2 節「自己建置」。

二、解壓縮
1. 開終端機，進到要放檔案的資料夾。
2. 執行：
    tar xzf omniplay-linux-x86_64-<commit 前 8 碼>.tar.gz
3. 執行：
    chmod +x omniplay omniplay-ytbg

三、啟動
1. 執行 ./omniplay --version，確認印出版號與 commit 前 8 碼。
2. 執行 ./omniplay browse --fake ./demo，開啟假資料的選片畫面。

四、系統需求
- Google Chrome 的 Widevine CDM，播放加密內容時需要。路徑見 docs/usage.md。
- 播放 YouTube 時，執行時要有 WebKitGTK 4.1（Ubuntu 套件 libwebkit2gtk-4.1-0，Arch 套件 webkit2gtk-4.1）。執行 ldd ./omniplay-ytbg 檢查。
- 缺少 libav 時，先執行 ldd ./omniplay，看哪個 .so 找不到，再用套件管理員安裝。

五、注意
- 只裝在自己的電腦。不要公開散布。
- 要移除時，刪除解壓縮的資料夾。
