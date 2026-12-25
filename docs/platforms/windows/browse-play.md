# Windows 版 `browse` 的播放（X1-WIN-PLAY-TEST、X1-windows-play、X1-windows-ui）

`omniplay.exe browse --fake <資料夾>` 按播放時，開另一個視窗，用路徑 B（`mfplay`）播放 Microsoft 的公開 PlayReady 測試內容。安全等級固定 SL2000。每部片都播同一段內容。沒有 `--fake` 時播 Netflix，見最後一節。

## 畫面

播放器視窗的 DirectComposition 樹有 2 層。下層是 Media Engine 的影片交換鏈，本程序只拿它的控制代碼。上層是 UI 圖層（wgpu，premultiplied alpha）。

UI 圖層用的是 Linux 版的播放畫面（`ui::Player`），所以控制列、返回按鈕、音軌與字幕面板、速度選單、右鍵選單、字幕的樣式與位置、播畢畫面和 Linux 版相同。下一集、選集、跳過片頭沒有做：這個播放器沒有集數資料。

## 按鍵

播放器視窗收 Linux 版播放畫面的全部按鍵。瀏覽視窗收下表的前 6 列，轉給播放器。

| 按鍵 | 動作 |
|---|---|
| `Space`、`K` | 暫停、繼續 |
| `←`、`→` | 退、進 10 秒 |
| `M` | 靜音（只關播放器的聲音，不改系統音量） |
| `F` | 全螢幕 |
| `Esc` | 關閉選單；退出全螢幕；否則返回 |
| `Q` | 返回；在播畢畫面按下時結束程式 |
| `↑`、`↓` | 音量 |
| `A`、`C`、`S` | 音軌與字幕面板、字幕開關、速度選單 |

關閉視窗也返回原本的畫面。位置與暫停狀態也寫在視窗標題。

## 測試假資料

測試片只有 1 條音訊、沒有字幕，所以：

- 音軌有 2 個項目「測試音軌 1」「測試音軌 2」，是同一條串流。切換時照真的流程做：清掉音訊 `SourceBuffer`，從目前位置送 init 與分段。聲音的語言不會改變。只支援同一編碼的音軌：播放中 Media Engine 不接受新增 `SourceBuffer`（`0x80700016`），換編碼要重建整個 `MediaSource`，沒有做。
- 字幕有 `zh-Hant`、`en`，是本機產生的 WebVTT，寫在暫存資料夾，播放結束時刪掉。每 4 秒 1 句，文字寫出開始時間。

## 測試用的環境變數

| 變數 | 作用 |
|---|---|
| `OMNIPLAY_NO_AUDIO=1` | 播放器一直靜音 |
| `NFVIEW_WIN_PLAY_FAIL=mpd\|license\|segment` | 讓該步驟失敗，不送那個請求，用來看錯誤畫面 |
| `NFVIEW_WIN_PLAY_CLEAR=1` | 只在 `browse --fake` 生效。改播未加密的公開測試片（Axinom `v7-Clear`，Tears of Steel），走同一個播放器，不送 license 請求。給截圖看比例、黑邊與 WASAPI loopback 用 |
| `NFVIEW_WIN_PLAYER_SCRIPT` | 在播放器執行 `NFVIEW_UI_SCRIPT` 的動作（`key=`、`menu=`、`sub=`、`track=`、`seek=`、`move=`、`tap=`），時間從播放器開啟起算。不存截圖 |
| `NFVIEW_UI_LAYOUT=1` | 印控制列、字幕、影片矩形的 `[ui] layout` 行 |

## log

播放器的行以 `[mfplay]` 開頭，畫面的行以 `[ui]` 開頭。播放中每 5 秒一行 `position t=<秒> paused=<true|false> frames=<已顯示> dropped=<丟棄> ui_frames=<UI 圖層已呈現>`，影格數由 Media Engine 統計，跳轉後歸零。切換音軌印 `audio switch track=<名稱> t=<秒>`，位置重新前進時印 `audio switch resumed ms=<毫秒> moved=<位置變化秒>`，跳轉後印 `seek resumed`。`position` 行後面接 1 行 `audio segments=<數> samples=<數> buffered=<起>-<訖> t=<秒> has_audio=<bool> muted=<bool> volume=<0.00>`：已送入音訊 `SourceBuffer` 的分段數與樣本數（AAC 影格，讀分段的 `trun` 標頭）、含目前位置的緩衝範圍（沒有時是 `none`）、引擎的靜音與音量（按 `M` 是 `volume=0.00`，`muted` 只由 `OMNIPLAY_NO_AUDIO` 決定）。通過條件見 issue #529。這些只證明音訊有送進播放器，不能證明有聲音。建立畫面時印 `tracks audio=<數> subs=<數>`。受保護的畫面在截圖中是黑色，畫面要用眼睛確認。

## Netflix 播放（X1-windows-play，REQ-XPL-034）

`omniplay.exe browse`（不加 `--fake`）。只有 Netflix，沒有 Disney+，預告停用。畫面和上面相同，但沒有字幕清單：「測試字幕」「測試音軌」只在 `--fake` 出現。

- 音軌清單：manifest 的可用音軌（HE-AAC，不含 `ASSISTIVE`），預設排第 1。非預設音軌在第 1 次選到時才抓索引，在下載執行緒做。重建工作階段時沿用選的音軌名稱。解析 manifest 後印 `audio_tracks=<解析到>/<manifest> texts=<解析到>/<manifest>`。實機行為還沒測（REQ-XPL-035 (3)）。

- 身分：`msl::Client::windows_edge`（#463 實測的值）。目錄、海報、播放都用同一個 User-Agent。網站給的 ESN 字首不是 `NFCDIE-03-` 時不做握手。
- 程式：`mfcontent.rs`（manifest、license、分段、進度回報）、`nfsession.rs`（結束順序、重建，單元測試在任何平台跑）、`mfbrowse.rs`（視窗與迴圈）。
- 結束順序：`engage`＋`stop` 排入佇列 → license release → 關閉 CDM 工作階段。
- 播畢停在播畢畫面，license 到離開該畫面才釋放。
- 睡眠或硬體情境重設：釋放舊 license，重建工作階段、重取 license，從同一位置繼續，保留暫停、速度與字幕選擇。最多 3 次。
- 播畢畫面上睡眠：不重建。在播畢畫面按重播或跳轉時才重建。播畢畫面上硬體情境重設：結束播放，回瀏覽視窗。
- 視窗放在瀏覽視窗的位置；超出螢幕工作區時移入，比工作區大時縮小。client 區最小 640x360（邏輯像素）。
- 播放器最小化時，瀏覽視窗的按鍵照常處理；`F` 先還原視窗。
- 每個工作階段只送 1 次 license 請求，失敗不重試。
- 還沒做：下一集、選集、跳過片頭、字幕、串流網址過期後重開。
