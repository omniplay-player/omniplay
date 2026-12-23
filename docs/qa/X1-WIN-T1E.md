# qa 報告：X1-WIN-T1E（Netflix 網頁版在 Edge 用的 DRM）

- **依據：** `docs/platforms/windows/research.md` 9.2 節 T1-E。REQ-XPL-033（T3-P）要用本項記錄的值。
- **日期：** 2026-12-23
- **執行：** 使用者在 home 操作。結果經另一個 session 轉給 lead，lead 寫成紀錄並判讀。qa 沒有操作 home，本報告引用 lead 的紀錄。
- **判定：** 部分完成。播放資訊已記錄，DRM 是 Widevine L3。**沒有記到 PlayReady。** manifest 的欄位（第 5 步）沒有做。

## 環境

- 電腦：home，Windows 11 Pro 組建 22621，RTX 3060 Ti。
- 瀏覽器：Edge 159.0.4402.72，使用者自己的 Edge profile。
- Netflix 設定檔 #2。Netflix 租約 X1-WIN-T1E（lead 08:3x 發，做完後 lead 收回）。
- 片：83162991，EVANGELION:1.11 YOU ARE (NOT) ALONE（2007，1 小時 41 分）。

## 步驟與結果

| 步驟 | 結果 |
|---|---|
| 1. 申請租約 | lead 發 X1-WIN-T1E |
| 2. 在 Edge 開 Netflix 並登入 | 完成。使用者的 Edge profile，設定檔 #2 |
| 3. 播放 1 部電影 60 秒 | 完成。停在 82.7 秒 |
| 4. 播放資訊（`Ctrl+Alt+Shift+D`） | 完成，見下表 |
| 5. manifest 的 `drmType`、`drmVersion`、profiles、`esnAccessor` | 略過，沒有記錄 |
| 6. 關分頁、歸還租約、確認 license 已釋放 | 用 `WM_CLOSE` 關閉整個 Edge 視窗，播放停在 82.7 秒。lead 收回租約。license 已釋放（用下 1 次 Netflix 播放確認），見「license 釋放」一節 |

播放資訊（約 60 秒後）：

| 項目 | 值 |
|---|---|
| Version | 6.0067.142.911 |
| User-Agent | `Edg/159` |
| ESN 前 2 段 | `NFCDIE-03`（沒有記錄完整值） |
| **KeySystem** | **`com.widevine.alpha.SW_SECURE_DECODE`** |
| KeyStatus | 2 把 key（540、1080），都是 usable |
| 位元率 a/v | 192／1242 |
| 解析度 | 1920x1080，vmaf 93 |
| Video | `video/mp4 codecs=avc1.640028`（avchigh） |
| Audio | ja，2.0，`mp4a.40.42`（xhe-aac） |
| 字幕 | zh-Hant，imsc1.1 |
| 畫格 | 23.976 fps，dropped 0，corrupted 0 |
| HDR | support: false (disabled) |
| 錯誤碼 | 沒有 |

## 判讀（lead）

- Netflix 網頁版在 home 的 Edge 選了 Widevine 軟體解碼（L3），沒有選 PlayReady。研究文件預期 Edge 用 PlayReady。
- 可能的原因 **[不確定]**：
  - 使用者 profile 的 PlayReady 不能用，或網頁版沒有選它。winni 的 T0 中，使用者 profile 的 SL3000 是 null，暫時 profile 有 SL3000（`docs/qa/X1-WIN-T0.md`）。
  - 本專案的 mfprobe 在 SL3000 出現 `engine error 4 code=0x8004B821`，winni 與 home 都相同（`docs/qa/X1-windows-mfprobe.md`、`docs/qa/X1-windows-build.md`）。Edge 可能遇到同一個系統問題，所以 Netflix 改用 Widevine。
- REQ-XPL-033（T3-P）要用 T1-E 記錄的 PlayReady `drmType`、`drmVersion` 與 profiles。這次沒有這些值，T3-P 先不做。
- 不改用路徑 A（Widevine）。REQ-XPL-030 與決定 63 不變。本次的 Widevine 結果只做紀錄。

## 未完成的項目

1. PlayReady 的 KeySystem 與 profiles：沒有記到。
2. 第 5 步的 manifest 欄位：沒有記錄。

lead 的下一步：

- (a) home 的 T0：用暫時的 profile 加 CDP，查 `com.microsoft.playready.recommendation` 與 `.3000`。另確認使用者 profile 的圖形加速，以及 `edge://gpu` 的 Video Decode。
- (b) X1-WIN-SL3000：查 `0x8004B821`。修好或找到原因後，看 Edge 會不會改選 PlayReady。
- (c) (a) 確認使用者 profile 能用 PlayReady 之後，用 1 部沒有進度的片重做 T1-E，記錄 PlayReady 的 KeySystem 與 profiles。

## license 釋放（第 6 步）

- home 關閉 Edge 視窗後，沒有再操作 Netflix。
- 網頁播放器在頁面關閉時會不會送 release，沒有紀錄可以證明 **[不確定]**。
- 確認方式（lead 決定）：看 T1-E 之後 Linux 上的下 1 次 Netflix 播放。
  - 下 1 次播放可以是使用者的 omniplay-dev，或 qa 用 Netflix 租約的播放。
  - 這次播放的 `E123` 是 0 行，就判定 license 已釋放。
  - 出現 E123 時，qa 立刻通知 lead。
- 結果：已釋放。
  - 確認的播放：使用者的 omniplay-dev，2026-12-23 09:22:10 開始播放 81642115（81642096 的 1 集）。這是 T1-E 之後 Linux 上第 1 次送 license 請求的 Netflix 播放。
  - log：`license request id=81642115`，接著 `license ok: 2 usable key(s)`，之後開始播放。
  - 使用者的 log 整份 `E123` 是 0 行（09:38 查看）。
  - qa 只讀使用者的 log，沒有操作使用者的程式。

## 其他

- 設定檔 #2 在 83162991 留下約 1 分 22 秒的進度。播放前這部片沒有進度條，按鈕是「播放」。之後的正片實測不選這部片。
- 83162991 也是 DEF-COLLECTION-IMG 要開詳細頁的片。那項只看詳細頁，不播放，不受影響。
- 紀錄沒有 cookie、token、license 內容與 ESN 的完整值。
