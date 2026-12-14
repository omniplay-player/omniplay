# Rust 原生播放器（GUI 版）— spec

## 目標

用 Rust 寫一個原生 GUI 播放器，取代現在的 nfplay + mpv。在 Netflix 1080p 播放時，CPU 與記憶體用量要明顯低於 Chrome。

| 指標 | Chrome（實測） | nfplay + mpv（實測） | 本版目標 |
|---|---|---|---|
| CPU（單核 = 100%） | 95–110% | 43–45% | 40% 以下 |
| 記憶體（PSS） | 約 970 MiB | 860–1000 MiB | 300 MiB 以下 |

量測方法與 `docs/player/plan.md` 相同：`tools/measure.sh`，同一集、1080p、播放中量 60 秒。

## 硬界線（沿用 `docs/player/spec.md`）

- 不取出、不印出、不儲存內容金鑰。
- 加密內容的影片由 CDM 解密並解碼（`DecryptAndDecodeFrame`）。不嘗試讓 CDM 只解密，也不繞過 license 規則。
- 沒有加密的內容可以用 libav 在本程序內解碼，條件見 AGENTS.md 硬界線與 lead 決定 54（`handoff/KICKOFF-lead.md`）。
- 解碼後的畫面與解密後的音訊只留在本程序記憶體中。不寫檔，不經管線送到其他程序。
- Cookie 與 MSL 工作階段金鑰只存在 `~/.config/nfplay/`（權限 600），不進 log。
- 介面不使用 Netflix 的商標、logo 與品牌配色。程式名稱與主題另定。

## 範圍

第一階段（播放器）：

- 播放一部片或一集：影片、音訊、字幕、播放控制、跳轉。
- 從命令列輸入網址或 id 啟動。

第二階段（瀏覽）：

- 首頁清單、片名詳細頁、影集選集、搜尋、海報。
- 回報觀看進度，讓「繼續觀看」更新。

不做：下載離線觀看、HDR、HEVC、AV1、多聲道輸出、Chromecast。

## 架構

```
             ┌─────────── 網路執行緒 ───────────┐
manifest ──> │ 影片 fMP4 下載 ─> 拆樣本 ─┐       │
             │ 音訊 fMP4 下載 ─> 拆樣本 ─┼─┐     │
             │ 字幕 WebVTT 下載 ─> 解析   │ │     │
             └───────────────────────────┼─┼─────┘
                                         │ │
CDM 執行緒：影片 DecryptAndDecodeFrame <─┘ │   音訊 Decrypt <─┘
     │ I420 畫面                            │ AAC 樣本
     v                                      v
 畫面佇列（8 張）                    音訊解碼執行緒：libavcodec + libswresample
     │                                      │ f32 PCM
     v                                      v
 GUI 執行緒：wgpu 上傳 YUV 貼圖 ─ shader 轉 RGB    cpal 輸出（PipeWire）
             egui 控制列與字幕                       │
             依音訊時鐘決定顯示哪一張 <──── 音訊時鐘 ─┘
```

### 模組

| 模組 | 內容 | 狀態 |
|---|---|---|
| `cdm` | CDM 載入、license、解密、解碼 | 已有，加 `ResetDecoder` |
| `msl`、`netflix` | 登入、manifest、license、release | 已有 |
| `mp4` | fMP4 解析、PIFF/senc、Annex B | 已有，加 sidx 解析 |
| `av` | libavcodec + libswresample binding（bindgen），只用音訊解碼與重取樣 | 新寫（影片 bench 的 binding 擴充） |
| `engine` | 下載、解碼、佇列、時鐘、跳轉、暫停；不依賴 GUI | 新寫 |
| `audio_out` | cpal 輸出、音訊時鐘、音量 | 新寫 |
| `video_out` | wgpu YUV 貼圖、BT.709 轉色 shader、等比例縮放 | 新寫 |
| `subs` | WebVTT 解析、依時間取字幕 | 新寫 |
| `ui` | egui 播放畫面、控制列、快捷鍵；第二階段加瀏覽頁 | 新寫 |
| `catalog` | 目錄 API（第二階段） | 新寫，先研究寫成 `docs/catalog/` |

### 程式結構

同一個 crate 改成 library 加兩個執行檔：

- `src/lib.rs`：所有模組。
- `src/bin/nfplay.rs`：現有 CLI（login、play、bench、測試指令）。
- `src/bin/nfview.rs`：GUI 播放器。

mpv 路徑保留在 CLI，作為對照組。

## 關鍵設計

### 時鐘與同步

- 音訊是主時鐘：時鐘 = 已送進 cpal 的樣本數 ÷ 取樣率 − 輸出延遲。
- 每次重畫時，取 pts ≤ 時鐘的最新一張畫面顯示，比它舊的畫面丟棄。
- 畫面比時鐘早超過 1 張的時間，就等下一次重畫。
- 沒有音訊時，改用系統單調時鐘。

### 佇列與記憶體上限

| 佇列 | 上限 | 約略記憶體 |
|---|---|---|
| 已解碼畫面 | 8 張 | 1080p 約 24 MiB |
| 已下載未解碼的影片片段 | 2 個 fragment | 約 5 MiB |
| 音訊 PCM | 1 秒 | 約 0.4 MiB |

佇列滿了，上游執行緒就暫停，直到佇列有空位。

### 跳轉

1. 讀取影片與音訊串流的 sidx，建立「時間對應位元組位置」的索引。sidx 的位置在 manifest 的 `sidx.offset`、`sidx.size`。
2. 依目標時間找到所在的 fragment，用 HTTP Range 從那裡開始下載。
3. 清空所有佇列，呼叫 CDM `ResetDecoder` 與 `avcodec_flush_buffers`。
4. 從 fragment 開頭解碼。pts 小於目標時間的畫面與音訊直接丟棄。

### 畫面輸出

- 三張 R8 貼圖：Y 為全尺寸，U、V 為一半尺寸。每張畫面用 `queue.write_texture` 上傳。
- Shader 使用 BT.709、limited range（16–235）轉 RGB。
- 畫面依視窗大小等比例縮放，空白處填黑色。
- 只在有新畫面、或介面有變化時才重畫。

### 字幕

- 格式：Netflix WebVTT（`webvtt-lssdh-ios8`），不加密。
- 解析時間、文字，以及 `<i>`、`<b>` 標記。
- 支援 `line:`、`position:` 定位。
- 用 egui 繪製文字，加描邊或半透明底。
- CJK 字型在執行時從系統載入（Noto Sans CJK）。找不到時顯示警告並使用預設字型。
- 預設語言用設定值，預設 `zh-Hant`。強制字幕（forced narrative）一律顯示。

### 錯誤處理

| 狀況 | 處理 |
|---|---|
| E123（同時播放名額已滿） | 顯示訊息，提供「重試」按鈕 |
| 網路中斷 | 重試 3 次，失敗後暫停並顯示訊息 |
| CDM 解碼錯誤 | 跳過該 fragment，記錄次數；連續 3 個失敗就停止播放 |
| 視窗關閉、Ctrl-C、SIGTERM | 一律先送 license release，再結束 |

## 驗收條件

| 項目 | 條件 |
|---|---|
| 影音同步 | 誤差小於 50 ms（用測試影片的同步測試片段量） |
| 跳轉 | 拖動後 1 秒內恢復播放 |
| 字幕 | 時間與 Netflix 網頁版一致，中文正常顯示 |
| 效能 | 達到「目標」表中的數字 |
| license | 結束後 Netflix 沒有殘留的播放名額（立刻再播一次不會出現 E123） |
| 安全 | 程式執行期間，只有下列目錄會出現新檔案：`~/.config/nfplay/`（cookie、MSL 金鑰）、`$XDG_DATA_HOME/nfplay/cdm/`（CDM 裝置憑證，只在第一次佈建時寫入）、`$XDG_CACHE_HOME/nfview/posters/`（海報圖片，第二階段）。log 中沒有 cookie 或金鑰 |
