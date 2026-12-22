# qa 報告：UX-DETAIL-COLLECTION-NF

- **Issue：** #422（PR #424）。UX-DETAIL-COLLECTION 的第 2 段（REQ-UX-081 (5)、(6)）。
- **合併 commit：** `097e4957`（0.7.0）。執行檔用 `git archive` 取出後 build，31801792 bytes，和 platform 的報告相同。
- **日期：** 2026-12-21
- **方式：** issue #422 的驗收 1、2。`browse --fake` 7 次。
- **執行環境：** 每次用新的暫時 `HOME` 與 4 個 `XDG_*`。開視窗的指令加主 tree 的 `tools/headless.sh`。設 `OMNIPLAY_NO_AUDIO=1` 與 `NFVIEW_UI_LAYOUT=1`。視窗 1280x720。假資料取自 `097e4957` 的 `tests/fixtures/browse`。只用假資料，沒有送服務的請求。直接播放用假目錄的公開測試內容。
- **開詳細頁：** 選設定檔，搜尋完整片名，按 `Enter`（`2:key=enter;4:key=slash;5:text=<片名>;7:key=enter;8:key=enter`）。
- **請求數：** 數每次 log 的 `[fake] detailmodal`、`[fake] similars id=`、`[fake] titlegroup` 行。
- **截圖：** 只在 qa scratchpad，判讀後刪除。
- **7 次的結束碼都是 0。** `panic`、`unknown action` 與 `script: bad` 都是 0 行。

| 次 | 片 | 操作 |
|---|---|---|
| a | 89801（有系列的電影） | 截圖 |
| f | 89801，加 `--fake-fail titlegroup:0:60` | 截圖 |
| t | 89802（沒有系列的電影） | 開詳細頁 |
| s | 89803（影集，有系列資料） | 開詳細頁 |
| p | 89801 | 點選集第 2 張卡片（640,600），第 16 秒 `Esc`，截圖 |
| d | 89801 | 開詳細頁，`Esc`，再搜尋同一部片開詳細頁，`Enter` 播主片（假目錄），`Esc` |
| g | 89801，加 `--fake-fail similars:0:60` | 截圖 |

## 結果：PASS（假資料）。Netflix 實測待租約

| 次 | detailmodal | similars | titlegroup | `collection=` | `similar=` | 其他 |
|---|---|---|---|---|---|---|
| a | 1 | 1（`n=3`） | 1（`n=7`） | `7:3x3 card=301x308 top=436 corners=kind,len,len,kind,len,kind,len` | `3:3x1 top=1466` | `collection ready count=7` |
| f | 1 | 1（`n=3`） | 失敗 | `-` | `3:3x1 top=436` | 1 行 `error page=details collection (catalog: network error (3 retries failed))` |
| t | 1 | 不送（`similars not sent: no similars`） | 不送 | `-` | `-` | — |
| s | 1 | 不送 | 不送 | `-` | `-` | 影集 |
| p | 1 | 1 | 1 | 回來後 `7:3x3 top=436` | 回來後 `3:3x1 top=1466` | 見下方 |
| d | 2 | 2 | 2 | 每次 `7:3x3 top=436` | `3:3x1 top=1466` | 開 2 次，每次各 1。播主片回來後沒有再送 |
| g | 0（失敗） | 失敗 | 不送 | `-` | `-` | 1 行 `error page=details detailmodal …` |

| 條件 | 結果 |
|---|---|
| 1. REQ-UX-081 (5) 注入錯誤 | PASS。f：詳細頁照常開啟。截圖沒有選集區塊與空的標題，「類似影片」在原本選集的位置（`top=436`）。log 1 行失敗 |
| 2. REQ-UX-081 (6) 請求數（假目錄） | PASS。有系列的電影每次開詳細頁 detailmodal、similars、titlegroup 各 1 次（a、p、d）。影集與沒有系列的電影不送 titlegroup（s、t） |
| 播完回詳細頁不重送 | PASS。p：`collection play index=1 id=89812`，`Esc` 後 `back from play id=89812`、`resume id=89801`，3 種請求仍各 1 次，區塊還在。d：主片 `play end … via=Esc` 後 `page=details ready`，沒有新的請求 |
| log 沒有片名 | PASS。7 次的 log 用 `rg -c '選集|測試'` 檢查。只有 p、d 各 1 行 `[ui] bar title: <片名>`，這是播放畫面原有的 log |

- a 截圖：標題是「選集測試系列」，左邊有圖示（不再加「《》選集」）。第 1 列的右上角是「共 26 集」「1 小時 27 分鐘」「1 小時 9 分鐘」。
- g：`--fake-fail similars` 在假目錄讓 `DetailModal` 失敗，所以沒有選集與類似影片。和 platform 的 DEF-TRAILER-NOID 報告記的行為相同。
- d 原本要測「重新開啟」。第 2 次搜尋後焦點已在結果上，第 1 個 `Enter` 就開了詳細頁，第 2 個 `Enter` 播了主片（假目錄的公開測試內容）。結果仍可用：播主片回來後沒有重送請求。

## v0.7.0-rc.1 Netflix 實測

- **判定：** PASS（驗收 2，Netflix）。另有 1 項發現：7 張卡片中 3 張沒有圖片。
- **日期：** 2026-12-22 20:44（r1）
- **版本：** v0.7.0-rc.1（`db917099`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `31af36fd17610953`）
- **租約：** `RC-v0.7.0`（lead 發，到 21:39）。qa 在 21:05 歸還。
- **執行方式：** `tools/nflease.py run -- tools/headless.sh omniplay-rc browse`（主 tree 的工具）。設 `OMNIPLAY_NO_AUDIO=1` 與 `NFVIEW_UI_LAYOUT=1`。視窗 1280x720。
- **開詳細頁：** 搜尋片名，按 `Enter` 2 次。背景的檢查程式在每次 `Enter` 前讀 log 的頁面與焦點，不符就結束 omniplay。這次沒有結束。
- **log：** 寫檔前過濾 `eyJ`、`Bearer` 與 URL 參數。只在 qa scratchpad，不進 repo。
- **片：** 83162991（電影，有系列）。開詳細頁後滑鼠移到畫面中間，往下捲 3 次，`Esc` 離開。沒有播放。

| 項目 | 結果 |
|---|---|
| 卡片數 | `collection ready count=7`。layout 行 `collection=7:3x3 card=301x308 top=657 corners=kind,len,len,len,len,len,len`。網頁版也是 7 張（`docs/qa/NF-OBS-TG139.md`） |
| `DetailModal` | 1 次（`[catalog] detailmodal keys=` 1 行） |
| `VideoDetailsModalSimilars` | 1 次（`similars request` 1 行，`[catalog] similars n=25`） |
| `PreviewModalVideoTitleGroup` | 1 次（`[catalog] titlegroup n=7` 1 行） |
| 區塊順序 | 選集 `top=657`，類似影片 `similar=25:3x9 card=301x308 top=1688` |
| license | 0 行。E123 0 行。`panic` 0 行 |

- 驗收 2（REQ-UX-081 (6)）在 Netflix 上成立：有系列的電影開 1 次詳細頁，3 種請求各 1 次。

## 發現：選集 3 張卡片沒有圖片

- 選集的 7 個 id（`docs/qa/NF-OBS-TG139.md`）中，3 個的 342x192 圖片失敗：

| id | log |
|---|---|
| 81033445 | `[poster] failed key=81033445_342x192`，原因 `response is not a JPEG or PNG` |
| 81033473 | `[poster] failed key=81033473_342x192`，原因相同 |
| 60024788 | `[poster] failed key=60024788_342x192`，原因相同 |

- 另外 4 個（83162991、70129020、70297628、83163001）是 `disk hit`，有圖片。
- 整次的圖片：`disk hit` 51 行，`fetch` 21 行，`failed` 3 行。失敗的 3 個都是選集的 id。
- [推論] PR #424 的不確定事項是 `variables` 沒有 `opaqueImageFormat`。服務可能給了 JPEG、PNG 以外的格式。qa 沒有記錄圖片的內容，不確定格式。
- 交 lead 判斷是否開缺陷。

## 其他

- 驗收 3、4（單元測試、build、test、clippy、regress、PR check）由 platform 驗證，見 `docs/test-reports/UX-DETAIL-COLLECTION-NF.md`（合計 1024 passed，failed 0）。
