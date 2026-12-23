# T2：路徑 B 探測程式 `mfprobe` 的執行步驟

任務 X1-windows-mfprobe，需求 REQ-XPL-031、REQ-XPL-032，lead 決定 55、147、148。

## 1. 內容

`omniplay.exe mfprobe` 用路徑 B 播放 Microsoft 的公開 PlayReady 測試內容。

| 項目 | 值 |
|---|---|
| 播放管線 | Media Engine（`IMFMediaEngine`）、系統的 MSE（`IMFMediaSourceExtension`）、Media Engine 的 EME（`IMFMediaKeys2`）、系統的 PlayReady |
| 畫面 | Media Engine 自己的交換鏈。程式只把交換鏈的控制代碼交給 DirectComposition |
| 聲音 | 系統的受保護管線解密、解碼、播放。程式不經手 PCM |
| key system | 先試 `com.microsoft.playready.recommendation.3000`（SL3000）。系統不支援時改用 `com.microsoft.playready.recommendation`（SL2000） |
| 工作階段 | 只用暫時工作階段（`MF_MEDIAKEYSESSION_TYPE_TEMPORARY`） |
| 測試內容 | Tears of Steel，DASH，CENC（AES-CTR），H.264 與 AAC：`https://test.playready.microsoft.com/media/profficialsite/tearsofsteel_4k.ism/manifest.mpd` |
| 影片軌 | 高度 1080 以下、位元率最高的軌：1920x860，5820064 bit/s |
| license 伺服器 | `https://test.playready.microsoft.com/service/rightsmanager.asmx?cfg=(persist:false,sl:<3000 或 2000>)`。`sl` 用實際取得的等級 |
| 播放時間 | 預設 60 秒。播放 10 秒後印畫面大小 |
| 連線 | 只連 `test.playready.microsoft.com`。不連任何串流服務，不需要帳號 |
| 寫入的檔案 | 系統的 PlayReady 把自己的狀態寫在 `%LOCALAPPDATA%\omniplay\playready`。程式不寫 challenge 與 license |

## 2. 參數

`omniplay.exe mfprobe [秒數] [--sl 2000|3000] [--no-audio] [--license-sl 2000|3000]`

| 參數 | 意思 |
|---|---|
| `秒數` | 執行的秒數。預設 60，最小 11 |
| `--sl 3000` | 只試 SL3000。系統不支援時失敗 |
| `--sl 2000` | 只試 SL2000 |
| `--no-audio` | 診斷用。不建聲音的 SourceBuffer，不下載聲音。EME 設定不變。見 `sl3000.md` |
| `--license-sl 2000\|3000` | 診斷用。只改 license URL 的 `sl`，key system 與 robustness 仍照 `--sl`。`license ok level=` 印的是 key system 的等級 |

## 3. 執行步驟（使用者在 winni）

前提：

- winni 的桌面已登入。ssh 的工作階段沒有桌面，不能用（lead 決定 147 第 4 點）。
- 有 PR 的 `windows` check 產出的 `omniplay-windows` artifact。lead 告知 run 編號。

步驟：

1. 把 artifact 的 `omniplay.exe` 放到 1 個空資料夾，例如 `C:\omniplay-t2`。
2. 在這個資料夾開啟「命令提示字元」（`cmd`）。
3. 執行下面的指令：

   ```
   cmd /v:on /c "omniplay.exe mfprobe 2> mfprobe.log & echo exit=!ERRORLEVEL!"
   ```

4. 視窗開啟後，等影片出現。
5. 播放約 30 秒時，按 `Win+Shift+S` 截取整個視窗。把圖存成 `mfprobe.png`。
6. 等程式自己結束（約 60 秒）。不要關閉視窗。
7. 記下命令提示字元印出的 `exit=` 的值。
8. 截圖的影片區域是黑色時，記下你在螢幕上看到的內容：有沒有畫面、有沒有聲音。受保護的畫面在截圖中可能是黑色。

注意：

- 不要改用 PowerShell 的 `2>&1`。PowerShell 5.1 會把每一行包成錯誤紀錄。
- 不要在播放中拖動或縮放視窗。畫面大小在開始時決定。

## 4. 交回的內容

| 項目 | 內容 |
|---|---|
| `mfprobe.log` | 程式的 log |
| `mfprobe.png` | 播放約 30 秒時的截圖 |
| 結束碼 | `exit=` 的值 |
| 目視結果 | 截圖是黑色時才要：畫面與聲音有沒有出現 |

檔案可以經 `ssh winni` 取回（lead 決定 147 第 4 點）。

## 5. log 的判讀

成功時 log 有下面的行（順序可能不同）：

```
[mfplay] content=https://test.playready.microsoft.com/media/profficialsite/tearsofsteel_4k.ism/manifest.mpd
[mfplay] key system com.microsoft.playready.recommendation.3000 robustness=3000
[mfplay] la_url cfg=(persist:false,sl:3000)
[mfplay] challenge len=<位元組數>
[mfplay] license len=<位元組數>
[mfplay] license ok level=SL3000
[mfplay] source open
[mfplay] swapchain shown
[mfplay] playing
[mfplay] size=1920x860
[mfplay] 60 s done
```

| log | 意思 | 下一步 |
|---|---|---|
| `key system ...3000 not available code=<錯誤碼>` | 系統不支援 SL3000，改試 SL2000 | 記下錯誤碼。後面有 `license ok level=SL2000` 時，SL2000 可以播放 |
| `license ok level=SL3000` 或 `SL2000` | 系統的 PlayReady 收下 license | qa 報告記下等級 |
| `license error code=<錯誤碼>` | 測試伺服器拒絕，或系統的 PlayReady 不收 license | 記下錯誤碼，交回 log |
| `size=<寬>x<高>` | 播放 10 秒時的影片原始大小 | qa 報告記下解析度 |
| `engine error <代碼> code=<錯誤碼>` | Media Engine 播放失敗 | 交回 log。lead 判斷是否改做法 B（決定 148） |
| `error: ...` 而且 `exit=1` | 程式失敗 | 交回 log |

- REQ-XPL-031 驗收 (3)：用 `rg -i 'challenge|license' mfprobe.log` 搜尋。結果只能是 `challenge len=`、`license len=`、`license ok level=`、`license error code=` 這 4 種行。
- log 不印 challenge、license 與金鑰的內容。
