# Android 原生 player 可行性研究（X0-android）

本文件照 `docs/platforms/plan.md` 第 5 節的範本回答 8 項問題，對應 `docs/requirements/platforms.md` 的 REQ-XPL-001～005、020～025。平台 id 是 `android`（手機與平板）。

研究方式：只讀公開文件與開源程式。研究期間沒有送請求到任何串流服務的網域，沒有登入，沒有下載受保護的內容，沒有安裝 Android SDK 或模擬器。本文件沒有 token、cookie、API 金鑰或內容金鑰的實際值。

Android 系列（`androidtv`、`firetv`）的研究引用本文件，只寫差異。所以第 1、3、5、7 節寫完整的共用內容。

## 0. 來源與標記

### 0.1 來源

| 代號 | 來源 | 版本 |
|---|---|---|
| MDRM | Android API 參考 `android.media.MediaDrm` | https://developer.android.com/reference/android/media/MediaDrm（2026-12-14 讀取） |
| M3DRM | Media3 ExoPlayer 的 DRM 指南 | https://developer.android.com/media/media3/exoplayer/drm（2026-12-14 讀取） |
| M3 | Media3 原始碼 | https://github.com/androidx/media ，最新的 release 標籤 `1.12.0-rc01`（2026-11-25） |
| KNF | Kodi 附加元件 `plugin.video.netflix` 的 `resources/lib/utils/esn.py` | https://github.com/CastagnaIT/plugin.video.netflix commit `7accc24cfbf2bf798c037996119e08e6334d64cb`（2025-08-24） |
| KNFW | 同一專案的 Wiki「FAQ (Errors)」與「Expert settings」 | https://github.com/CastagnaIT/plugin.video.netflix/wiki |
| KFORUM | Kodi 論壇的 Netflix 附加元件討論串 | https://forum.kodi.tv/showthread.php?tid=329767 |
| GPP | Google Play 開發者政策「Device and Network Abuse」 | https://support.google.com/googleplay/android-developer/answer/9888379（2026-12-14 讀取） |
| ADV | Android 開發者驗證的公告 | https://developer.android.com/blog/posts/android-developer-verification-rolling-out-to-all-developers-on-play-console-and-android-developer-console（2026-03-30，2026-09-29 更新） |
| ADV27 | 開發者驗證 2027 年擴大到全球的報導 | https://www.heise.de/en/news/Starting-January-2027-Google-expands-Android-developer-verification-worldwide-11534186.html |
| D0 | 本專案的 Disney+ 研究 | `docs/disney/research.md`（分支 `D0`，commit `248ee07`） |
| 本 repo | `src/msl.rs`、`src/nfsource.rs`、`src/events.rs`、`src/subs.rs`、`Cargo.toml` | 分支 `X0-android` 的起點 `f188899` |
| 第三方 | 服務支援範圍的第三方網頁與搜尋結果摘要 | 各節列出網址 |

- 串流服務的說明中心也是服務的網域，本研究沒有開啟。說明中心的內容只取自搜尋引擎的摘要，標 **[不確定]**。
- KNF 以官方 Android App 的 ESN 連線（第 2.2 節）。本專案不可以照用。本文件只把它當作「伺服器怎麼判斷 Android 用戶端」的背景。

### 0.2 標記

- **[不確定]**：文件或原始碼沒有直接證明。第 9 節有對應的實測項目。
- **[背景]**：官方 App 或其他專案的做法。只用來理解伺服器，不列為可採用的方案。

---

## 2. license 伺服器對非官方 Android 用戶端的要求

**結論：要實測，預期不可行。** Netflix 與 Disney+ 都不在 Android 的瀏覽器播放。所以 Android 上沒有「網頁用戶端」的身分可用。

REQ-XPL-025 規定原生平台照平台瀏覽器的公開協定。服務只接受官方 App 時，判定不可行。實測 T1 確認瀏覽器的行為。T1 證實不能播放時，本平台判定不可行，研究依 REQ-XPL-002 停止。

### 2.1 判斷規則

依 lead 決定 55、56 與 REQ-XPL-025，Android 版能用的身分只有 1 種：

- 協定：Android 上的 Chrome 使用的網頁協定。
- User-Agent：Chrome 與 Android。不可以寫 Linux、Windows 或 ChromeOS。
- ESN：網站給 Android 上的 Chrome 的字首。
- DRM：系統的 Widevine（MediaDrm），不修改。Android 上的 Chrome 也用 MediaDrm 播放 EME 內容，所以 DRM 部分和瀏覽器相同。

不可以用的身分：

- 官方 App 的 ESN 字首（例如 `NFANDROID1-PRV-`、`NFANDROID2-PRV-`）、App id、簽章、API 金鑰。
- Chrome「要求電腦版網站」的 User-Agent。這個 User-Agent 宣稱 Linux 桌面，屬於「宣稱其他作業系統」。

### 2.2 Netflix

| 項目 | 內容 | 來源 |
|---|---|---|
| 網頁版支援的平台 | Windows、Mac、Linux（不保證）、ChromeOS、iPad、Meta Quest。沒有 Android 手機與平板 | Netflix 說明中心「Netflix supported browsers and system requirements」（node 30081）的搜尋結果摘要 **[不確定]** |
| Android 的說明 | 說明中心的 Android 頁面只寫從 Google Play 安裝 App，沒有寫瀏覽器 | Netflix 說明中心 node 23939 的搜尋結果摘要 **[不確定]** |
| 手機瀏覽器的行為 | 在手機瀏覽器按播放，網站要求下載 App | 第三方：https://www.noteburner-video.com/articles-and-tips/watch-netflix-on-phone-without-app.html |
| 唯一的繞過方式 | 把瀏覽器切到電腦版網站。違反 REQ-XPL-025，不採用 | 第三方：https://www.tunesbank.com/video/watch-netflix-without-the-app.html |
| Android 上的非官方用戶端 **[背景]** | KNF 在 Android 用 `NFANDROID1-PRV-`（手機與平板）或 `NFANDROID2-PRV-`（TV）加裝置型號與 Widevine system id 組成 ESN | KNF `esn.py:125-197` |
| 裝置類別 **[背景]** | ESN 的類別字母：`P` 手機、`T` 平板、`C` ChromeOS 平板、`B` 機上盒、`E` 智慧螢幕 | KNF `esn.py:136-147` |
| 安全等級 **[背景]** | ESN 中有 `L3-` 表示 L3。L1 裝置的 ESN 沒有這段 | KNF `esn.py:150-152` |
| 解析度 **[背景]** | L1 且通過認證的 Android 裝置可到 4K。L3 或沒有認證的裝置是 540p | KFORUM、KNFW「Expert settings」 |

- 推論：Netflix 的伺服器依 ESN 字首分辨裝置類型，再決定 license 與解析度。Android 的 ESN 字首都屬於官方 App。
- 本專案在 Linux 用網站給 Chrome 的字首（`src/msl.rs:305-311` 從網站的 `esnAccessor` 取前 2 段）。Android 的 Chrome 如果拿不到播放頁，就沒有對應的字首。
- **[不確定]**：Android 上的 Chrome 打開網站時，`esnAccessor` 有沒有值，值的字首是什麼。網站可能給字首，但在播放前就要求下載 App。T1 記錄字首與播放結果。
- 只有網站真的在 Android 的 Chrome 播放時，本平台才可行。這時 license 請求由 MediaDrm 產生，內含裝置自己的憑證與真實的平台資訊。服務收到後照它的規則決定，本專案照單全收。

### 2.3 Disney+

| 項目 | 內容 | 來源 |
|---|---|---|
| 手機瀏覽器 | 不支援在手機與平板的瀏覽器播放，要求安裝 App | 第三方：https://www.technadu.com/what-devices-are-not-compatible-with-disney-plus/224293/ 與搜尋結果摘要 **[不確定]** |
| 電腦瀏覽器的解析度 | 720p | D0 第 5 節 |
| SG 的身分 **[背景]** | Android TV App 的 client id 與裝置註冊 | D0 第 0.2 節 |

- Disney+ 在本專案還在研究階段（D0），沒有實作。
- 結論和 Netflix 相同：要實測，預期不可行。T1 的步驟也適用 Disney+，等 Disney+ 的帳號與租約準備好再做。

### 2.4 Play Integrity 與裝置認證

- 官方 App 在 root 過或改過系統的裝置上，可能不能從 Google Play 安裝（Netflix 說明中心 node 23939 的搜尋結果摘要 **[不確定]**）。這是官方 App 與商店的限制，不是 license 伺服器的限制。
- license 伺服器看到的是 MediaDrm 產生的 challenge。challenge 裡有裝置的 Widevine 憑證（含 system id 與安全等級）。本專案不修改它。
- **[不確定]**：服務的 license 伺服器有沒有另外要求 Play Integrity 的判定。公開資料沒有寫。本專案不能產生官方 App 的 Play Integrity 判定，也不可以偽造。如果服務要求，判定不可行。

### 2.5 結論與停止條件

| 服務 | 結論 | 實測 |
|---|---|---|
| Netflix | 要實測，預期不可行。網頁版不在 Android 播放 | T1 |
| Disney+ | 要實測，預期不可行。網頁版不在手機瀏覽器播放 | T1（Disney+ 版） |

- T1 的結果是「網站要求下載 App，不播放」時：本平台判定不可行。pm 依 REQ-XPL-002 在 roadmap 記錄。研究停止。
- T1 的結果是「Chrome 可以播放」時：記下 ESN 字首與 manifest 請求的 profiles，照第 8 節拆任務。
- 本文件的第 1、3～7 節照 issue #95 的要求寫完。理由：`androidtv`、`firetv` 的研究會引用這些內容，而且 T1 之前結論還不是「不可行」。
