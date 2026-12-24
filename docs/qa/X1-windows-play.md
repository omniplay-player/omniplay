# qa 報告：X1-windows-play

- **Issue：** #534
- **版本：** v0.19.0-rc.4
- **執行檔（Windows）：** `omniplay.exe`，用 `v0.19.0-rc.4` tag 建置，`--version` 的 commit 是 `043bc511`（和 tag 相同）。
- **日期：** 2026-12-24
- **來源：** win-lead 在 home 實機執行，結果在 #534 的留言（22:08）。qa 依留言寫本報告。本機 Linux 的部分由 qa 執行。
- **判定：** (1)、(2)、(3)、(5) PASS。(6) 的 `SL2000` 與 `960x540` PASS，profiles 與 `drmType` 不能判定（log 沒有印）。(4) 是 lead 裁定的例外（#672）。

## 方式

- 電腦：home，Windows 11 Pro 組建 22621，RTX 3060 Ti，1920×1080、125%、SDR。
- 租約：coordinator 發的 home 票（`--seconds 120`，播 1 次）。播放前前景閒置超過 5 分鐘。
- 指令：`nflease.py run -- omniplay.exe browse`，靜音。送出的 license 請求 1 次。
- 片子：電影 `83101758`。播放前、播放後卡片都是 `progress=false`。播約 22 秒後關閉播放視窗。
- 截圖只截本程式的視窗。播放中那張的影像區像素最大值是 0（沒有截到解碼畫面）。截圖沒有上傳。

## 結果（REQ-XPL-034）

| 驗收項目 | 結果 | 判定 |
|---|---|---|
| (1) 播 5 分鐘、60 秒內出現畫面、license、start、keepAlive | 補測（22:34）：按播放約 2 秒後 `playing`，連續播約 308 秒。`license ok level=SL2000`，`start position=0 ok`，`keepAlive position=60、120、181、241、302 ok`（5 次）。影格 7310（t=304.8 秒，約 24 fps），`dropped=0` | PASS |
| (2) 按返回：stop、release，網頁版進度 5 分鐘 ±30 秒 | 補測：按 `Esc`，`stop position=308 ok`、`license released`、`session closed`、`end via=Esc`。網頁版沒有開，照 lead 的替代做法讀首頁的進度：重新啟動 `browse`，這個節目在「繼續觀看」第 1 個，進度條 36/168 px（21.4%），約 307 秒（±9 秒） | PASS |
| (3) 播放中關閉視窗：stop、release | `[mfplay] window closed` → `license released` → `session closed` → `end via=window`，回到詳細頁。`stop position=22 ok`。之後已歸還租約 | PASS |
| (3) 之後在 Linux 播 1 集沒有 E123 | 見「Linux 部分」：播 59 秒，`E123` 0 行 | PASS |
| (4) 睡眠 30 秒再喚醒 | 沒有做。lead 裁定列為 v0.19.0 的例外（#672） | 例外 |
| (5) log 搜尋 cookie 的值、`eyJ`、`Bearer` | 22:08 的 log：`eyJ` 0 筆，`Bearer` 0 筆，cookie 的值 0 筆。補測的 log：`eyJ` 0 筆，`Bearer` 0 筆，`NetflixId=`（含 `SecureNetflixId=`）後面帶值 0 筆，重新啟動後的 log 也是 0 筆。只有名稱的 `[catalog] cookies NetflixId SecureNetflixId updated` 不算（lead 裁定，#534） | PASS |
| (6) `license ok level=SL2000`、`size=960x540` | 都有 1 行 | PASS |
| (6) profiles 與 `drmType` | 2 次的 log 都沒有印 manifest 請求的 profiles 與 `drmType`，沒有查 | 不能判定 |
| (7) 請求參數和 #463 相同 | review 的項目 | 不適用 |

## 補測（(1)、(2)、(5)，22:34～22:39）

- 來源：win-lead 在 #534 的留言。
- 租約：coordinator 發的 home 票（`--seconds 600`，播 1 次）。播放前前景閒置超過 5 分鐘。結束後 `license released`，已歸還。
- 指令：`nflease.py run -- omniplay.exe browse`，靜音。license 請求 1 次。
- 片子：節目 `81749761` 的 1 集（video id `81748512`，長度 1431 秒）。播放前卡片 `progress=false`，`start_ms=0`。
- log 的 `E123` 0 筆。
- 播放結束後，win-lead 為了讀進度另外開了 3 次 `omniplay.exe browse`，沒有經過 `nflease.py run`。這 3 次只讀目錄與首頁，沒有開播放器，沒有送 license 請求。

## Linux 部分（REQ-XPL-034 (3)）

- 租約：X1-WINPLAY-LINUX（Netflix，lead 發），2026-12-24 22:12～22:20。home 的票 22:09 已收回（`license released`）。
- 執行檔：`omniplay-rc`，`omniplay 0.1.0 (043bc511)`。
- 片子：《怪奇物語》第 1 季第 4 集 `80077371`。播放前用 `catalog episodes` 確認書籤 `-`。
- 結果：22:19 開始，`license ok`，第 1 格畫面在 0.499 秒。`start position=0 ok`，`stop position=59 ok`，`license released`。log 的 `E123` 0 行，`decode_errors=0`。
- 播後的書籤約 59 秒。之後的正片實測不選這集。

## 其他觀察

- 首頁與「電影」分頁讀得到。`Enter` 開詳細頁。
- 影格：t=4.3 到 19.4 秒，影格 108 到 469（約 24 fps），`dropped=0`。
- 進度回報：`start position=0 ok`、`engage position=22 ok`、`stop position=22 ok`。
- log 沒有 E123，沒有錯誤行。
- 聲音沒有測（靜音執行）。rc.4 的 Windows 版沒有音訊統計，只能看時間軸前進。

## 未完成

- (6) 的 profiles 與 `drmType`：log 沒有印。要確認時，請 lead 決定查法。
- (4) 睡眠喚醒：v0.19.0 的例外（#672），使用者同意時再排。
