# Rust 原生播放器（GUI 版）— plan

依 `docs/gui/spec.md` 實作。每個里程碑先用公開測試內容驗證（Shaka Sintel：1080p H.264、多語字幕），最後才接 Netflix。

## 第一階段：播放器

| 里程碑 | 內容 | 驗收條件 |
|---|---|---|
| G0 | 改成 library + 兩個執行檔（`nfplay`、`nfview`）；CLI 行為不變 | `nfplay test-play`、`nfplay play` 照常可用 |
| G1 | `av`：libavcodec + libswresample binding；HE-AAC/AAC 解碼成 f32 PCM | 解完測試音軌，樣本數與時長相符 |
| G2 | `audio_out`：cpal 輸出與音訊時鐘 | 測試音軌完整播出，時鐘與牆鐘誤差小於 50 ms |
| G3 | `video_out` + `engine`：wgpu 顯示 CDM 解碼的畫面，依音訊時鐘同步 | 測試影片影音同步播放；**第一次效能量測**，和 spec 的目標表對照 |
| G4 | `subs`：WebVTT 解析與繪製 | Sintel 中文與英文字幕時間正確 |
| G5 | `ui`：控制列、快捷鍵、全螢幕、字幕與音軌選單 | 所有控制都能操作 |
| G6 | 跳轉：sidx 索引、Range 下載、`ResetDecoder` | 任意位置跳轉後 1 秒內恢復播放 |
| G7 | 接 Netflix：登入、manifest、license、release、E123 重試 | 播完一集，結束後立刻再播不會出現 E123；**第二次效能量測**（Netflix 1080p） |

G3 完成後就能量到大部分效能數字。如果 CPU 或記憶體明顯超過目標，先找原因，再做 G4 以後。

## 第二階段：瀏覽

| 里程碑 | 內容 | 驗收條件 |
|---|---|---|
| B0 | 研究目錄 API，寫成 `docs/catalog/api.md`（參考 plugin.video.netflix） | 文件涵蓋首頁清單、詳細資料、季與集、海報、搜尋、繼續觀看 |
| B1 | `catalog`：取得上面各項資料 | 指令列印出首頁各排片名 |
| B2 | 海報下載、解碼、磁碟快取、記憶體上限 | 瀏覽時記憶體不超過上限 |
| B3 | 首頁、詳細頁、選集、搜尋頁 | 從首頁點進一集並開始播放 |
| B4 | 觀看進度回報（MSL events） | 網頁版「繼續觀看」顯示正確位置 |

## 新增相依套件

| 套件 | 用途 |
|---|---|
| `eframe` / `egui`（wgpu 後端） | 視窗、介面 |
| `wgpu` | YUV 貼圖與 shader |
| `cpal` | 音訊輸出 |
| `bindgen`（已有） | libavcodec、libswresample binding |
| `image` | 海報解碼（第二階段） |

## 風險

| 風險 | 影響 | 對策 |
|---|---|---|
| egui 與自訂 wgpu 畫面整合 | 畫面無法嵌入介面 | 用 `egui_wgpu` 的 callback 畫影片，egui 只畫上層；不行再改成 wgpu 直接畫底層 |
| CDM 解碼速度波動 | 掉格 | 畫面佇列保留 8 張；監看丟棄的張數 |
| GPU 驅動的記憶體用量 | 超過 300 MiB 目標 | G3 實測；必要時調整 wgpu 設定（關閉不需要的功能） |
| Netflix 改協定 | 無法播放 | MSL 與目錄 API 集中在 `msl`、`catalog` 模組，方便更新 |
| 目錄 API 沒有公開文件 | B 階段卡住 | 先做 B0 研究，確定可行再實作 |
