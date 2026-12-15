# Changelog

各版本的變更紀錄。每一版的段落在出版正式版前由 pm 寫入，格式見 `docs/workflow/release.md`。

## v0.3.1

v0.3.0 的修正版：跳轉延遲、播放記憶體、播放畫面的返回按鈕。

### 播放

- 從選片畫面進入播放後，播放畫面左上角有「返回」按鈕，回到詳細頁（DEF-PLAY-BACK）。

### 效能

- 跳轉時第 1 個片段從 1.7～2.0 MB 降到 0.3～0.5 MB，跳轉後的第一個畫面比較快出現（G6-SEEK-FIX2）。
- 播放時只用 Vulkan，只載入開機顯示卡的驅動。公開測試內容播放的記憶體（PSS）從 313～327 MiB 降到 220～232 MiB（TD-PSS-VULKAN）。
- 自己設定 `VK_LOADER_DRIVERS_SELECT` 時，程式照使用者的設定，不改驅動的選擇（TD-PSS-VULKAN）。

### 測試與量測

- 跳轉時間的判定值改成扣掉測試內容主機的回應時間：`resume_ms - (v_ttfb - v_req)`。暫停中跳轉用 `frame_ms` 代替 `resume_ms`。上限 1000 ms 與 3000 ms 不變（`docs/requirements/player.md` 第 27 行）。

### v0.3.0 未通過項目的結果

- **REQ-BRW-062（從瀏覽播放的記憶體）：** 通過。PSS 220～231 MiB，CPU 27.2～27.8%。
- **G6-SEEK 跳轉時間（REQ-PLAY-020、021、023）：** 依新判定值通過。原始值有 3 筆超過 1000 ms（1139、1221、1336 ms），時間都在等測試內容主機回應。新判定值是 90.6、104.1、211.6 ms。

### 未通過驗收，待重做

- **和網頁版對照的項目：** REQ-BRW-002、003、010、012、020、021、030 本版仍沒有驗收。

### 已知問題

- 暫停中跳轉後，畫面停在 480p 的低解析度，繼續播放後才回到 1080p。0.5.0 修正（G6-SEEK-NFLOW）。
- Netflix 的跳轉不用低解析度軌，只受益於第 1 個片段變小。0.5.0 再評估（G6-SEEK-NFLOW）。
- E123 的「重試」按鈕仍只用模擬的 E123 驗收。

## v0.3.0

瀏覽 Netflix 的片庫，從瀏覽頁直接播放。

### 瀏覽

- `nfview browse` 開啟選片畫面：首頁各排、詳細頁、季與集、搜尋（B1、B3）。
- 海報下載後存在磁碟快取，記憶體有上限（B2）。
- 從詳細頁開始播放，播完或結束後回到詳細頁。回到詳細頁前先釋放 license（B3-PLAY）。
- 送出觀看進度。從「繼續觀看」的位置開始播放。看完的單集從頭播放（B4、B4-WIRE、B4-FIX）。
- 修正真實帳號的目錄讀取失敗、搜尋沒有結果、影集只有 1 季（DEF-CATALOG-SITE、DEF-SEARCH）。

### 播放

- 同時播放名額已滿（E123）時，畫面有「重試」按鈕。同一程序內重新取得 license，前一次的 license 只釋放 1 次（G7-RETRY、DEF-E123-MSG）。
- 切換音軌時，新音軌就緒前繼續播放舊音軌，畫面不再停住（TD-AUDIO-SWITCH-GAP、TD-SWITCH-END）。
- 字幕預設沒有底框，每行白字加 1 層黑色陰影。用 `--sub-bg-opacity <0-100>` 或 `NFVIEW_SUB_BG_OPACITY` 加底框（DEF-SUB-BG）。

### 修正

- 釋放 license 期間再按 Ctrl-C，程式等釋放完成才結束（DEF-NFVIEW-CTRLC2、DEF-BROWSE-CTRLC）。v0.2.0 的已知問題已修正。
- `nfplay` 播放中收到 SIGINT 時，license 照常釋放（DEF-RC2-SIGINT，v0.2.0-rc.3 已含）。
- 畫面上的錯誤訊息不寫服務名稱（DEF-BRAND-TEXT）。

### 文件

- 使用說明 `docs/usage.md`：安裝、登入、播放、瀏覽、字幕參數、重試、繼續觀看（DOC-USAGE、DOC-USAGE-2）。

### 測試與量測

- `tools/regress.sh` 一次跑完回歸測試（TD-REGRESS）。
- `tools/lowload.sh` 等系統負載降低後才量測（TD-LOADGATE）。
- 量測規則文件 `docs/workflow/measure.md`（DOC-MEASURE、DOC-MEASURE-2）。
- 修正 `tools/measure.sh` 在程序中途結束時的負值（DEF-MEASURE）、`test-seek` 的 `from=-`（DEF-SEEK-FROM）、偶發失敗的單元測試（DEF-FLAKY-ROW）。清掉 clippy 警告（TD-CLIPPY）。目錄請求可以注入網路錯誤（B-INJECT）。
- 研究文件：跳轉延遲 `docs/perf/seek.md`（TD-SEEK-LATENCY）、記憶體組成 `docs/perf/memory.md`（TD-PSS-BUDGET）。

### 未通過驗收，待重做

- **REQ-BRW-062（從瀏覽播放的記憶體）：** CPU 27.1% 通過。PSS 327 MiB，超過 300 MiB。單獨 `test-play` 也是 325～326 MiB，原因在播放器本身。v0.3.1 修正（TD-PSS-VULKAN）。
- **和網頁版對照的項目：** REQ-BRW-002、003、010、012、020、021、030 要求內容「和網頁版相同」。qa 沒有網頁版可以對照，這次沒有驗收。指令與畫面的輸出都正常。
- **G6-SEEK 跳轉時間（REQ-PLAY-020、021）：** v0.2.0 的未通過項目，本版沒有變。v0.3.1 修正（G6-SEEK-FIX2）。

### 已知問題

- E123 的「重試」按鈕只用模擬的 E123 驗收（`NFVIEW_FAKE_E123`，lead 決定 52）。真實的 E123 要另一台裝置占住名額，本版沒有測。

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
