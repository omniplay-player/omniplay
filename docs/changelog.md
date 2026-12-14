# Changelog

各版本的變更紀錄。每一版的段落在出版正式版前由 pm 寫入，格式見 `docs/workflow/release.md`。

## v0.2.0

第一個正式版。v0.1.0 沒有出正式版，它的任務全部含在本版（`docs/releases/abandoned.md`）。

### 播放

- `nfview play <id 或網址>` 播放 Netflix 影片。最高 1080p。畫面經 CDM 解碼，依音訊時鐘同步（G3-VIDEO、G3-SYNC、G7-PLAY、G7-AV）。
- AAC 音訊輸出與音量控制（G2-AUDIO、G5）。
- 對齊影片與音訊的時間原點。開頭的 priming 樣本不播出（G7-AV）。
- 結束時 license 只釋放 1 次。關閉視窗、按 `Q`、Ctrl-C、SIGTERM、播完都會釋放（G7-PLAY、G7-NET、G7-NET2、G7-NET3）。
- license 與 MSL 請求有逾時（G7-NET、G7-PLAY）。

### 操作介面

- 控制列：播放與暫停、進度條、音量、全螢幕、字幕選單、音軌選單（G5、G6-UI）。
- 快捷鍵：空白鍵、`K`、`F`、`M`、`Esc`、方向鍵（G5、G6-UI）。
- 跳轉：拖動進度條、左右方向鍵（G6-INDEX、G6-SEEK、G6-UI）。
- 切換音軌。播放到片尾時停在最後一格畫面（G6-SEEK、G6-UI）。
- 網路中斷時重試 3 次，失敗後暫停並顯示訊息（G6-SEEK、G6-UI）。
- 錯誤訊息使用中文，寫明原因與動作。
- 同時播放名額已滿（E123）時，顯示訊息後結束，不取得 license。名額空出後重新執行，6.11 秒出現畫面（REQ-PLAY-080，rc.2 用真實帳號驗收）。

### 字幕

- WebVTT 字幕，支援中日韓字型（G4-SUBS、G4-RENDER）。
- 字型用 mmap 載入，記憶體少約 37 MiB（G4-FONTMEM）。
- 只預先下載可能用到的字幕，快取上限 8 條（G7-SUBS、G7-SUBS-FIX）。

### 修正

- `nfplay` 結束時的 SIGSEGV 與 use-after-free（DEF-EXIT-SEGV、DEF-CTRLC-UAF、DEF-CDM-EARLY-DESTROY）。
- X11 離開全螢幕時視窗下移 28 px（DEF-X11-FS-POS、TD-X11-FS-RAPID）。
- 開播前暫停時 CPU 偏高、字幕下載失敗時選單和畫面不一致、`--subs` 檔案大小上限、mp4 box 大小溢位（G5-FIX）。
- 跳轉與重試的多項修正（G6-SEEK-FIX、G6-UI-FIX、DEF-SEEK-FROM）。

### 測試與量測

- `NFVIEW_AUDIO_STATS=1` 印出音訊統計，用來驗收聲音（TD-AUDIO-STATS）。
- 控制列只在內容改變時重畫（TD-UI-REPAINT）。
- `nfview test-seek` 驗收跳轉時間（G6-SEEK）。

### 未通過驗收，待重做

- **G6-SEEK 跳轉時間（REQ-PLAY-020、021）：** 低負載（load < 4）重測時，目標在 fragment 開頭的 6 次中 3 次超過 1000 ms（1091、1262、1292 ms），716 秒的目標 2 次都超過。其他目標 14 次都 ≤ 3000 ms。效能條件（條件 12）2 回結果不一致。修正任務是 G6-SEEK-FIX2（v0.3.0）。
- **REQ-PLAY-101（Netflix 1080p 效能）：** 唯一一次量測是 load 16～19 時的 60 秒：`cpu_avg=44.6%`、`pss_avg=304MiB`，超過上限（CPU 40%、PSS 300 MiB）。高負載的結果不能判定，又等不到低負載，所以列為未通過。同一次播放丟棄 0 張畫面，同步 p95 2.2 ms。v0.2.0-rc.2 的 Netflix 播放量到 PSS 351 MiB（沒有經低負載量測，只記錄）。

### 已知問題

- 播放中按 Ctrl-C，在釋放 license 期間再按 1 次時，程式立刻結束，license 沒有釋放。之後播放可能出現 E123。v0.3.0 修正（DEF-NFVIEW-CTRLC2）。
- 搜尋與瀏覽頁不在本版。
