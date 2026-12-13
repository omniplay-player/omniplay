# Rust Netflix 播放器 POC — plan

每個里程碑先用不需要 Netflix 的公開測試內容驗證，最後才接 Netflix。這樣風險最高的 CDM 部分可以先獨立確認。

| 里程碑 | 內容 | 驗收條件 |
|---|---|---|
| M0 | 載入 CDM | `nfplay cdm-info` 印出 CDM 版本，`InitializeCdmModule_4` 不當掉 |
| M1 | CDM 會話 | 建立 `ContentDecryptionModule_10`，對公開 Widevine 測試內容（Shaka 測試串流 + 公開 license proxy）產生 challenge、取得 license，`OnSessionKeysChange` 回報金鑰狀態 usable |
| M2 | 解密 + 解碼 | 對同一測試串流，demux → `Decrypt()` → FFmpeg 解出第一個畫面，存成 PNG 截圖（截圖是解碼後的單張畫面，供驗證用） |
| M3 | 播放 | SDL2 視窗播放測試串流，影音同步 |
| M4 | MSL | 用 cookie 完成 MSL 握手與認證，取得一部片的 manifest |
| M5 | Netflix 播放 | 用 M4 的 manifest 與 license 播放一部片 |

## 進度（2026-12-14）

| 里程碑 | 狀態 | 證據 |
|---|---|---|
| M0 | 通過 | `cdm-info` 印出 4.10.3112.0 |
| M1 | 通過 | `nfplay test-license`：5 把金鑰 usable |
| M2 | 通過 | `nfplay test-decrypt`：1300 個樣本全部解密成功 |
| M3 | 通過 | `nfplay test-play`：60 秒測試串流完整播完，畫面正常 |
| M4 | 通過 | cookie 登入、MSL handshake、licensedManifest、license、release 都成功 |
| M5 | 通過（無畫面驗證） | 1920x1080 H.264 串流由 CDM 解密並解碼，截圖正常 |

M5 的發現：

- Netflix 的影片金鑰（480p 與 1080p 都一樣）不允許 CDM 只解密，`Decrypt()` 回 kNoKey。影片必須走 `DecryptAndDecodeFrame()`，由 CDM 內部解碼。
- CDM 的 H.264 解碼器要 Annex B 輸入：把 4 位元組 NAL 長度換成 start code，IDR 前面補 SPS/PPS（加在第一段明文長度上）。`extra_data` 留空。
- CDM 輸出 I420 畫面，依時間戳重排後當成 Y4M 串流交給 mpv。音訊仍走只解密路徑。
- Netflix 片段的加密資訊用 PIFF `uuid`（a2394f52…）box，不是 `senc`。
- 沒有釋放的 license 會占住同時播放名額（E123），播完要送 release。

實作決定：

- 播放改用 libmpv（in-process stream callback `nfplay://`），不自己寫 SDL2 解碼與影音同步。解密後的 fMP4 只在記憶體中交給 mpv。
- CDM 只接收密文：cenc 把各 subsample 的密文串成一塊，cbcs 逐段解密。把明文一起送進 CDM 時，CDM 會對部分樣本回傳 kNoKey（測試串流第 94 個樣本）。這與 inputstream.adaptive 的做法相同。
- 目前不支援跳轉（seek）。

## 參考

- Chromium `media/cdm/api/content_decryption_module.h`（CDM 介面定義）
- xbmc/inputstream.adaptive `wvdecrypter/`（非 Chrome 宿主載入 CDM 的實作）
- CastagnaIT/plugin.video.netflix `resources/lib/services/nfsession/msl/`（MSL 實作）

## 解碼效能比較（2026-12-14，`nfplay bench`）

測試內容：Shaka 公開測試串流 Sintel，1920x818 H.264，4500 kbps，前 3000 個樣本。媒體先載入記憶體，計時範圍不含網路。每種模式跑 3 次，取範圍。

| 模式 | 說明 | 每張 CPU | 牆鐘時間 | 平均使用核心數 | max RSS |
|---|---|---|---|---|---|
| `cdm` | CDM 解密並解碼（Netflix 唯一允許的路徑） | 10.1–10.8 ms | 6.9–7.4 s | 4.4 | 293 MiB |
| `ffmpeg` | CDM 只解密 + libavcodec（自動多執行緒） | 8.3–8.8 ms | 4.3–4.9 s | 5.3–5.8 | 343 MiB |
| `ffmpeg1` | CDM 只解密 + libavcodec（單執行緒） | 6.8–6.9 ms | 20.4–20.6 s | 1.0 | 229 MiB |

即時播放 23.976 fps 時的預估 CPU（單核 = 100%）：`cdm` 約 25%，`ffmpeg` 約 21%，`ffmpeg1` 約 16%。

限制：Netflix 的影片金鑰不允許只解密，所以 `ffmpeg` 兩種模式只能用在允許只解密的內容。
