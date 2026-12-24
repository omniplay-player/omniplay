# Windows 版 `browse --fake` 的播放（X1-WIN-PLAY-TEST）

`omniplay.exe browse --fake <資料夾>` 按播放時，開另一個視窗，用路徑 B（`mfplay`）播放 Microsoft 的公開 PlayReady 測試內容。安全等級固定 SL2000。每部片都播同一段內容。沒有 `--fake` 的行為不變。

## 按鍵

播放器視窗與瀏覽視窗都收下面的按鍵。

| 按鍵 | 動作 |
|---|---|
| `Space`、`K` | 暫停、繼續 |
| `←`、`→` | 退、進 10 秒 |
| `M` | 靜音（只關播放器的聲音，不改系統音量） |
| `F` | 全螢幕 |
| `Esc` | 退出全螢幕；不在全螢幕時返回。載入中與錯誤畫面按下時返回 |
| `Q` | 返回 |

播完或按視窗的關閉鈕也返回原本的畫面。位置與暫停狀態寫在視窗標題。控制列、字幕、音軌由 X1-windows-ui 做。下一集不會自動接續。

## 測試用的環境變數

| 變數 | 作用 |
|---|---|
| `OMNIPLAY_NO_AUDIO=1` | 開始時靜音 |
| `NFVIEW_WIN_PLAY_FAIL=mpd\|license\|segment` | 讓該步驟失敗，不送那個請求，用來看錯誤畫面 |

## log

`[mfplay]` 開頭的行。播放中每 5 秒一行 `position t=<秒> paused=<true|false> frames=<已顯示> dropped=<丟棄>`，影格數由 Media Engine 統計，跳轉後歸零。受保護的畫面在截圖中是黑色，畫面要用眼睛確認。

## Netflix 播放（X1-windows-play，REQ-XPL-034）

`omniplay.exe browse`（不加 `--fake`）。只有 Netflix，沒有 Disney+，預告停用。

- 身分：`msl::Client::windows_edge`（#463 實測的值）。目錄、海報、播放都用同一個 User-Agent。網站給的 ESN 字首不是 `NFCDIE-03-` 時不做握手。
- 程式：`mfcontent.rs`（manifest、license、分段、進度回報）、`nfsession.rs`（結束順序、重建，單元測試在任何平台跑）、`mfbrowse.rs`（視窗與迴圈）。
- 結束順序：`engage`＋`stop` 排入佇列 → license release → 關閉 CDM 工作階段。
- 睡眠或硬體情境重設：釋放舊 license，重建工作階段、重取 license，從同一位置繼續。最多 3 次。
- 每個工作階段只送 1 次 license 請求，失敗不重試。
- 還沒做：下一集、選集、跳過片頭、字幕、音軌切換、串流網址過期後重開。
