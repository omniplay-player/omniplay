# qa 報告：DEF-NF-PROFSW-PATH

- **Issue：** #504（PR #506）
- **合併 commit：** `ccebc4ae`（0.13.0）
- **日期：** 2026-12-23～24
- **判定：** FAIL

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
