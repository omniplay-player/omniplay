# 登入狀態的管理（lead 管理）

使用者規則（2026-12-15）：各服務的登入狀態都由 lead 管理。其他角色要用時，向 lead 申請。本檔不含任何 credential。

## 範圍

登入狀態包含瀏覽器設定檔目錄與 cookie 檔。目前有下列幾處：

| 服務 | 位置 | 用途 | 保留 |
|---|---|---|---|
| Netflix | `~/.config/omniplay/netflix/`（舊路徑 `~/.config/nfplay/`） | omniplay 播放與瀏覽 | 長期保留 |
| YouTube | `~/.cache/omniplay/yt-test/webkit/`（MiniBrowser，WebKitGTK 4.1） | R-youtube-free 的 T1 | 保留到 R-youtube-free 的重測做完，之後由 lead 刪除 |
| YouTube | `~/.cache/omniplay/yt-test/chrome/`（Chrome） | R-youtube-free 的 T5～T7；YouTube 的 T1～T6 觀察與 U2 取 cookie（決定 197） | 保留到 Y-ADS-PLAY 的實測做完，之後由 lead 刪除 |
| YouTube | `~/.config/omniplay/youtube/`（omniplay 的 cookie，`omniplay login youtube`） | omniplay 的 YouTube 播放與選片 | 長期保留 |
| YouTube | `~/.config/omniplay/youtube/browser/`（Chrome，沒有 CDP 埠） | U3 重新登入取 cookie（#804）；之後給 Y-LOGIN-BROWSER 的專用瀏覽器用（決定 208） | 長期保留 |
| Netflix 網頁版 | `~/.cache/omniplay/nf-web/chrome/`（Chrome，CDP `127.0.0.1:9336`，啟動時加 `--disable-extensions`） | UX-FLOW 的網頁版觀察（lead 決定 73） | 保留到 UX-FLOW 的觀察做完，之後由 lead 刪除 |
| Disney+ | `~/.cache/omniplay/disney-test/chrome/`（Chrome，CDP `127.0.0.1:9335`） | D0 的 T1、T2、T4 | 保留到 D1 的帳號實測（T3、T6～T12）做完，之後由 lead 刪除 |
| Apple TV | `~/.cache/omniplay/appletv-test/chrome/`（Chrome，CDP `127.0.0.1:9339`，啟動時加 `--disable-extensions`） | APPLETV-OBS 與 R-APPLETV 的 T1～T4 觀察（決定 250、254、256） | 保留到 Apple TV 的第 1 個播放任務驗收完，之後由 lead 刪除 |
| Apple TV | `~/.config/omniplay/appletv/`（omniplay 的登入狀態）與 `~/.config/omniplay/appletv/browser/`（專用的 Chrome，沒有 CDP 埠，決定 208 的做法） | omniplay 的 Apple TV 登入與播放（決定 256） | 長期保留。登入任務合併後才建立 |
| Anthropic API key | `~/.config/claude-oauth/api.token`（使用者的 claude-oauth 工具的 `api` profile，檔案 600，目錄 700） | `claude -p` 的角色（決定 257 補充 1）。只由 `tools/review_run.py` 在起程序時讀 | 長期保留 |

新增位置時，lead 先更新這張表。目錄權限設成 700。

## 硬規則

- 帳號與密碼只由使用者輸入。
- 任何角色都不讀、不印、不記錄 cookie、token、帳密的值。
- 不讀上表目錄裡的檔案。不複製、不移動這些目錄。不 commit 這些目錄的任何內容。
- 程式自己讀登入狀態（例如 omniplay 讀 Netflix 的 cookie），這不算讀取。

## 登入

1. lead 開瀏覽器或登入指令，停在登入頁。
2. lead 通知 coordinator（`w1A:pCP`）。coordinator 通知使用者。
3. 使用者自己輸入帳密。
4. lead 確認登入成功。只看畫面或狀態碼，不讀 cookie。

YouTube 與 Disney+ 帳號實測的瀏覽器視窗開在使用者桌面，聲音照常輸出。這個例外只限這 2 種帳號實測。其他測試照舊用 `tools/headless.sh`。

## 申請與歸還

- Netflix：照 `handoff/NETFLIX-SESSION.md` 的租約。
- 其他服務：
  1. 申請：`herdr agent prompt w1A:pAT "CRED 申請 <服務> <TaskID>"`。
  2. lead 在下方「目前交接」寫下交給誰、可以做什麼、到幾點。lead 在 issue 留言通知申請方。
  3. 申請方只用 lead 交給它的瀏覽器或指令。不自己開新的瀏覽器，不改設定檔目錄。
  4. 用完：`herdr agent prompt w1A:pAT "CRED 歸還 <服務> <TaskID>"`。lead 關閉瀏覽器，清空「目前交接」。
- 同一個服務同一時間只交給 1 個角色。

## 目前交接

| 服務 | 交給 | 內容 | 期限 |
|---|---|---|---|
| Apple TV | qa（APPLETV-OBS7，#1058 失敗的觀察） | CDP `127.0.0.1:9339`（`~/.cache/omniplay/appletv-test/chrome/`，已登入，無頭，`--mute-audio`）。只在頁面內開 1 次電影頁，記 `uts/v3/movies` 請求的 header 與參數名稱。不播放 | qa 送「歸還 9339」為止 |
| YouTube | qa（Y-MEMBERS-OBS） | CDP `127.0.0.1:9337`（`~/.cache/omniplay/yt-test/chrome/`，已登入，無頭，`--mute-audio`）。只讀頁面本來收到的回應，不播放會員影片 | qa 送「歸還 9337」為止 |
| YouTube（未登入） | qa（Y-MEMBERS-OBS） | CDP `127.0.0.1:9338`（暫時的設定檔 `~/.cache/omniplay/anon-12270328/chrome/`，無頭，`--mute-audio`）。歸還時 lead 刪除這個設定檔 | qa 送「歸還 9338」為止 |

注意：`127.0.0.1:9222` 是使用者平常的 Chrome。不要連到這個埠。

系統裝了 KDE Plasma 的瀏覽器整合擴充功能（`cimiefiiaegbelhefglklhhakcgmhkai`，`/usr/share/google-chrome/extensions/`）。它只處理媒體控制，不擋廣告。新開的測試用 Chrome 加 `--disable-extensions`，不載入它。
