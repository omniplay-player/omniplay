# Rust Netflix 播放器 POC — spec

## 目標

在 Linux 上用 Rust 寫一個原生播放器，用使用者自己的 Netflix 帳號播放影片。

## 不做的事（硬界線）

- 不取出、不印出、不儲存內容金鑰。
- 解密後的影音樣本只在記憶體中送進解碼器，不寫入檔案、不經管線送到其他程序。
- 不繞過、不修改 Widevine CDM。只透過 CDM 的公開介面使用它。

## 已知限制

- Linux 只有 Widevine L3（軟體 CDM），Netflix 對 L3 最高給 720p，有時 1080p。沒有 4K、沒有 HDR。
- 違反 Netflix 使用條款。帳號有被停權的風險，由使用者承擔。
- Netflix 改協定時會壞。參考實作是 CastagnaIT/plugin.video.netflix（Python）。

## 環境（2026-12-14 實測）

| 項目 | 值 |
|---|---|
| CDM | Chrome 附的 `/opt/google/chrome/WidevineCdm/_platform_specific/linux_x64/libwidevinecdm.so`，版本 4.10.3112.0 |
| CDM 介面 | module 4、interface 10、host 10/11 |
| CDM 支援的 codec | vp8、vp9、avc1、av01（沒有 HEVC） |
| 匯出符號 | `InitializeCdmModule_4`、`CreateCdmInstance`、`GetCdmVersion`、`DeinitializeCdmModule`、`VerifyCdmHost_0` |
| 工具鏈 | rustc 1.100.1、FFmpeg libavcodec 63、SDL2 2.32、GStreamer 1.28、libmpv 2.6 |

## 架構

```
NetflixId cookie ──> [msl] MSL 握手 + 使用者認證
                        │
                        ├─> manifest（DASH 軌道、PSSH）
                        └─> license（轉送 CDM 產生的 challenge）
                                         │
[net] 下載 fMP4 片段 ─> [demux] 拆樣本 + CENC 資訊 ─> [cdm] Decrypt()
                                                          │
                                         [decode] FFmpeg ─> [render] 視窗 + 音訊
```

| 模組 | 內容 |
|---|---|
| `cdm` | 用 `libloading` 載入 CDM；實作 `cdm::Host_10` 回呼。CDM 介面是 C++ 虛擬函式表，用一層小的 C++ shim 轉成 C ABI，再由 Rust 呼叫 |
| `msl` | Netflix MSL 協定：金鑰交換、使用者認證（NetflixId cookie）、manifest 與 license 請求 |
| `demux` | 解析 fragmented MP4（`moof`/`mdat`、`senc`/`saiz`/`saio`），取出每個樣本與它的 IV、subsample 範圍 |
| `decode` | FFmpeg（`ffmpeg-next`）解碼 H.264/VP9/AV1 與 AAC |
| `render` | SDL2 視窗與音訊輸出，先求能播，不做 UI |

## 認證方式

- 不在程式中輸入帳號密碼。Netflix 會擋非瀏覽器的密碼登入。
- 使用者在 Chrome 登入 Netflix，再把 `NetflixId`、`SecureNetflixId` cookie 存成本機檔案 `~/.config/nfplay/cookies.json`（權限 600）。
- 程式只讀這個檔案。cookie 不進 repo、不進 log。
