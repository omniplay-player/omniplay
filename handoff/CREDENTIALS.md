# 登入狀態的管理（lead 管理）

使用者規則（2026-12-15）：各服務的登入狀態都由 lead 管理。其他角色要用時，向 lead 申請。本檔不含任何 credential。

## 範圍

登入狀態包含瀏覽器設定檔目錄與 cookie 檔。目前有下列幾處：

| 服務 | 位置 | 用途 | 保留 |
|---|---|---|---|
| Netflix | `~/.config/omniplay/netflix/`（舊路徑 `~/.config/nfplay/`） | omniplay 播放與瀏覽 | 長期保留 |
| YouTube | `~/.cache/omniplay/yt-test/webkit/`（MiniBrowser，WebKitGTK 4.1） | R-youtube-free 的 T1 | 保留到 R-youtube-free 的重測做完，之後由 lead 刪除 |
| YouTube | `~/.cache/omniplay/yt-test/chrome/`（Chrome） | R-youtube-free 的 T5～T7 | 同上 |
| Disney+ | `~/.cache/omniplay/disney-test/chrome/`（Chrome，CDP `127.0.0.1:9335`） | D0 的 T1、T2、T4 | 保留到 D1 的帳號實測（T3、T6～T12）做完，之後由 lead 刪除 |

新增位置時，lead 先更新這張表。目錄權限設成 700。

## 硬規則

- 帳號與密碼只由使用者輸入。
- 任何角色都不讀、不印、不記錄 cookie、token、帳密的值。
- 不讀上表目錄裡的檔案。不複製、不移動這些目錄。不 commit 這些目錄的任何內容。
- 程式自己讀登入狀態（例如 omniplay 讀 Netflix 的 cookie），這不算讀取。

## 登入

1. lead 開瀏覽器或登入指令，停在登入頁。
2. lead 通知 coordinator（`w1A:p2`）。coordinator 通知使用者。
3. 使用者自己輸入帳密。
4. lead 確認登入成功。只看畫面或狀態碼，不讀 cookie。

YouTube 與 Disney+ 帳號實測的瀏覽器視窗開在使用者桌面，聲音照常輸出。這個例外只限這 2 種帳號實測。其他測試照舊用 `tools/headless.sh`。

## 申請與歸還

- Netflix：照 `handoff/NETFLIX-SESSION.md` 的租約。
- 其他服務：
  1. 申請：`herdr agent prompt w1A:p8 "CRED 申請 <服務> <TaskID>"`。
  2. lead 在下方「目前交接」寫下交給誰、可以做什麼、到幾點。lead 在 issue 留言通知申請方。
  3. 申請方只用 lead 交給它的瀏覽器或指令。不自己開新的瀏覽器，不改設定檔目錄。
  4. 用完：`herdr agent prompt w1A:p8 "CRED 歸還 <服務> <TaskID>"`。lead 關閉瀏覽器，清空「目前交接」。
- 同一個服務同一時間只交給 1 個角色。

## 目前交接

| 服務 | 交給 | 內容 | 期限 |
|---|---|---|---|
| Disney+ | qa（D0，issue #91），12-15 03:28 交接 | Chrome 的 CDP `127.0.0.1:9335`。只做 D0 的 T1、T2、T4 | 12-15 05:28 |
| YouTube | qa（R-youtube-free，issue #130），12-15 03:14 交接 | MiniBrowser 的 remote inspector `127.0.0.1:9334`（T1）；Chrome 的 CDP `127.0.0.1:9333`（T5～T7）。只做第 8 節的記錄 | 12-15 05:14 |

注意：`127.0.0.1:9222` 是使用者平常的 Chrome。不要連到這個埠。
