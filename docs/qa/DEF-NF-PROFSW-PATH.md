# qa 報告：DEF-NF-PROFSW-PATH

- **Issue：** #504（PR #506）
- **合併 commit：** `ccebc4ae`（0.13.0）
- **日期：** 2026-12-23～24
- **判定：** v0.13.0-rc.2 PASS（`ccebc4ae` 與 rc.1 是 FAIL，修正在 `ec48c62a`）

## 第 1 次（23:51）

- omniplay 的 Netflix 登入已經失效（`not logged in`），切換請求沒有送出。沒有驗證。

## 第 2 次（00:07～00:13，使用者重新登入後）

執行檔：`ccebc4ae` 的 release build。租約 NF-OBS-PROFSW-V，00:13 歸還。2 次 `browse`，log 都沒有 `HTTP 404`。

| 時間（程式內） | 動作 | log |
|---|---|---|
| 第 1 次 t=0.75 | 啟動時自動切到記住的 #1 | `#1 not switched (profiles: catalog: API error: profile switch: the service refused the profile): menu` |
| 第 2 次 t=0.78 | 同上 | 同上，接著出現設定檔選單 |
| t=5.04 | 在選單選 #2 | `switched #2`。catalog 印 `profile #2: already current, no request`，**沒有送切換請求** |
| t=8.09 | 首頁重讀 | `section=netflix ready rows=20`，`page=home ready rows=20` |
| t=14.04 | 開選單選 #1 | `#1 not switched (... the service refused the profile)` |
| t=23.04 | 開選單選 #2 | `switched #2`，`already current, no request`。首頁重讀 rows=20 |

- 結論：新的路徑回 200。`switch_request` 在 200、回應 `status` 不是 `success` 時，印 `the service refused the profile`。成功的 2 次都沒有送請求。實際切換到別的設定檔的請求都失敗。
- [推論] 新端點的回應格式和舊的不同，沒有 `status: success`。NF-OBS-PROFSW 沒有讀回應本文。
- 下一步：在網頁版讀新端點回應的鍵名，與 `status` 的值。00:09 我在 9336 開始讀，但 9336 的 Chrome 在那時停止了，沒有讀到。需要 lead 重開 9336 與 1 次租約。
- 使用者的設定：這 2 次執行把 Netflix 記住的設定檔寫成 #2（`remembered in services.json`）。

## v0.13.0-rc.1

- **版本：** v0.13.0-rc.1（`e17f1cf9`）
- rc.1 的程式和上面 2 次測試的 `ccebc4ae` 相同（切線在它之後）。結果相同：FAIL。
- 原因見 `docs/qa/NF-OBS-PROFSW.md` 的 NF-OBS-PROFSW2 節：新端點的回應沒有 `status`，切換靠 Set-Cookie。等 rc.2 的修正。

## v0.13.0-rc.2

- **版本：** v0.13.0-rc.2（`0c4e0dbc`，含修正 `DEF-NF-PROFSW-PATH-redo`，`ec48c62a`）
- **日期：** 2026-12-24 00:49～00:55
- **方式：** 租約 RC-v0.13.0-PROFSW。`tools/nflease.py run -- tools/headless.sh omniplay-rc browse`，用真實的登入狀態（omniplay 自己讀）。不播放，沒有 license。用設定檔選單切換。log 寫檔前過濾。
- 為了讓 2 次都送出請求，先切到 #1（不是目前的設定檔），再切回 #2。

| 時間 | 操作 | log | 判定 |
|---|---|---|---|
| 00:49 啟動 | 記住 #2，目前也是 #2 | `[catalog] profile #2: already current, no request`，`#2 in use` | － |
| 00:49 切到 #1 | 選單點 #1 | `switch #1`，`[catalog] cookies NetflixId SecureNetflixId updated`，`[catalog] profile #1: switched`，`section=netflix profile changed: reload`，`switched #1`，`remembered in services.json` | PASS |
| 00:53 啟動 | 記住 #1 | `[catalog] profile #1: already current, no request`。第 1 次換到的 cookie 已寫回，啟動時的設定檔就是 #1 | PASS |
| 00:53 切回 #2 | 選單點 #2 | `switch #2`，`cookies NetflixId SecureNetflixId updated`，`profile #2: switched`，`reload`，`switched #2`，`remembered in services.json` | PASS |

- 2 次都沒有 `HTTP 404`、`refused`、`cookie save failed`、panic。
- cookie：只看行是否存在，不看值。有 `cookies … updated`。程式只在寫回失敗時記 `cookie save failed`，2 次都沒有。
- 結束後 `omniplay-rc catalog search <詞>`：`[catalog] search 1753 ms`，有結果列。登入仍有效。
- 測試後 Netflix 目前與記住的設定檔都是 #2，和測試前相同。
- 意外：第 1 次的腳本第 2 次送 `p` 時，焦點在 Disney+ 區。這時開的是 Disney+ 的設定檔選單。腳本點到 #1，出現 PIN 畫面（`profile service=disney #1 PIN box`）。沒有輸入 PIN。Disney+ 仍是 #2。原因是 qa 的腳本，已通知 lead。
- 判定：PASS。
