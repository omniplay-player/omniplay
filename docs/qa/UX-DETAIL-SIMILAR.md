# qa 報告：UX-DETAIL-SIMILAR

- **Issue：** #414（PR #415）
- **合併 commit：** `e245a683`（0.7.0）。執行檔用 `git archive` 取出後 build，31748096 bytes，和 platform 的報告相同。
- **日期：** 2026-12-21
- **方式：** REQ-UX-012 的「類似影片」驗收 (a)～(d)。`browse --fake` 9 次（d 重做 1 次，見「其他」）。
- **執行環境：** 每次用新的暫時 `HOME` 與 4 個 `XDG_*`。開視窗的指令加主 tree 的 `tools/headless.sh`。設 `OMNIPLAY_NO_AUDIO=1` 與 `NFVIEW_UI_LAYOUT=1`。假資料取自 `e245a683` 的 `tests/fixtures/browse`。只用假資料，沒有送服務的請求。
- **開詳細頁：** 選設定檔，搜尋完整片名，按 `Enter`（`2:key=enter;4:key=slash;5:text=<片名>;7:key=enter;8:key=enter`）。
- **捲動：** 滑鼠移到 (640,400) 後，滾輪往下 15 格（`wheel=-15`），捲到底。
- **截圖：** 只在 qa scratchpad，判讀後刪除。
- **9 次的結束碼都是 0。** `panic`、`unknown action` 與 `script: bad` 都是 0 行。

| 次 | 片 | 視窗 | 操作 |
|---|---|---|---|
| a | 89701（電影，7 部類似影片） | 1280x720 | 截圖，捲到底，截圖 |
| n | 89701 | 1248x591 | 同 a |
| x | 89701 | 1888x951 | 同 a |
| b | 89702（影集，3 部） | 1280x720 | 同 a |
| c | 89703（沒有類似影片） | 1280x720 | 同 a |
| f | 89701，加 `--fake-fail similars:0:60` | 1280x720 | 同 a |
| k | 89701 | 1280x720 | 點第 1 張卡片（320,600），截圖，捲到底，截圖，`Esc`，截圖 |
| d | 89701 | 1280x720 | 捲到底，點第 3 列的卡片（320,500），截圖。點暗色區（60,600），截圖。點「關閉 Esc」（1085,120），截圖 |
| g | 89701 | 1280x720 | 點第 1 張卡片，捲到底，再點第 1 張卡片（3 層），`Esc` 3 次，每次截圖 |

## 結果：PASS

## (a) 7 部類似影片

`[ui] layout details` 的 `similar=` 段（讀完類似影片後、捲動前）：

| 次 | `similar=` | 整頁捲動 |
|---|---|---|
| a | `7:3x3 card=301x308 top=436 corners=kind,len,kind,len,kind,len,kind` | `off=0 max=778 content=1406 view=628` |
| n | 同 a | `off=0 max=908 view=499` |
| x | 同 a | `off=0 max=548 view=859` |
| b | `3:3x1 card=301x308 top=926 corners=kind,len,len` | `off=0 max=622 content=1250 view=628` |

- 開詳細頁時 `similar=-`。請求在詳細頁讀完後送出：`similars request id=89701`，16 ms 後 `similars ready count=7`，之後才有區塊。
- 截圖（a、x、b）：
  - 標題是「類似影片」。卡片 3 欄，x 座標 172～473、489～791、807～1108（1280 寬）。
  - 89701 的 7 張排成 3、3、1。捲到底後，第 3 列只有 1 張，右上角是「限定影集」。
- 卡片的內容和假資料相同：

| 序 | id | 右上角 | 分級 | 高畫質 | 年份 |
|---|---|---|---|---|---|
| 0 | 89711 | 迷你影集 | 16+ | 有 | 2024 |
| 1 | 89712 | 2 小時 7 分鐘（7620 秒） | 13+ | 有 | 2023 |
| 2 | 89713 | 共 16 集 | 18+ | 沒有 | 2022 |
| 3 | 89714 | 45 分鐘（2700 秒） | 普遍級 | 沒有 | 2021 |
| 4 | 89715 | 2 季 | 7+ | 有 | 2020 |
| 5 | 89716 | 1 小時 30 分鐘（5400 秒） | 16+ | 沒有 | 2019 |
| 6 | 89717 | 限定影集 | 13+ | 沒有 | 2026 |

- 序 3～5 的右上角從 x 的截圖讀取。其他從 a 的截圖讀取。
- 每張卡片有簡介，排滿 4 行，第 4 行結尾是「…」。
- 卡片上沒有「+」。
- 89702（b）的 3 張依序是 89711、89714、89712，和假資料的順序相同。右上角是「迷你影集」「45 分鐘」「2 小時 7 分鐘」。
- 卡片寬 301 在 3 種視窗寬度都相同。

## (b) 區塊順序

- 假資料沒有系列資料的電影，沒有測。選集區塊是 UX-DETAIL-COLLECTION 的範圍。
- 影集 89702：區塊在選集清單的下面（b 的截圖）。電影 89701：區塊在簡介的下面。

## (c) 沒有資料與查詢失敗

| 次 | log | 截圖 | 結果 |
|---|---|---|---|
| c（89703） | `[fake] similars id=89703 n=0`，`similars ready count=0`。`similar=- page off=0 max=0 content=375` | 沒有「類似影片」標題，簡介下面沒有空位 | PASS |
| f（注入失敗） | `[fake] similars failed (injected)`。`error page=details similars (catalog: network error (3 retries failed))` 1 行。`similar=- page off=0 max=0 content=376` | 詳細頁照常顯示，沒有「類似影片」標題與空位。滾輪不捲動 | PASS |

- 9 次的 log 用 `rg -c '類似|目標'` 檢查，都是 0。log 沒有片名。

## (d) 點卡片

| 次 | 操作 | log | 結果 |
|---|---|---|---|
| k | 點序 0 | `t=10.042 similar open index=0 id=89711`，`t=10.059 page=details ready ms=16 id=89711`，`similars ready count=2` | 17 ms 換成 89711。截圖有 2 張卡片（89701「1 小時 41 分鐘」、89702「迷你影集」） |
| k | `Esc` | `page=details resume id=89701`，`page=details back` | 回到 89701，`similar=7:3x3 … top=436`，`off=0 max=778`。沒有再送請求 |
| d | 捲到底後點序 6 | `t=14.034 similar open index=6 id=89717`，`t=14.051 ready ms=16 id=89717` | 89717 的詳細頁從頂端開始（`off=0`） |
| d | 點暗色區 | `page=details resume id=89701`，`page=details back` | 回到 89701，`off=778 max=778`，和點之前的捲動位置相同 |
| d | 點「關閉 Esc」 | `page=search back` | 關閉詳細頁，回到搜尋頁 |
| g | 3 層後 `Esc` 3 次 | `resume id=89711`、`resume id=89701`、`page=search back` | 89711 回到 `off=486 max=486`（點之前的位置）。89701 回到 `off=0` |

- 每次開詳細頁送 1 次 `similars request`。回到上一個詳細頁時沒有再送。

## 其他

- 「Netflix 只多送 `VideoDetailsModalSimilars`」由 review 與單元測試確認，見 `docs/test-reports/UX-DETAIL-SIMILAR.md`（passed 1005，failed 0）。
- Netflix 實測（`[catalog] similars n=<數目> keys=<鍵名>` 與卡片數）要租約，另外申請。結果加在本報告。
- 觀察，不在本任務的驗收：
  - 捲到底時，右上角的「關閉 Esc」按鈕固定不動，蓋住第 2 列第 3 張卡片右上角的文字（a 的截圖，1280x720）。platform 的報告在 1920x1080 也記了同一件事。
  - 第 1 次 d 在捲動的慣性還沒停時（滾輪後 1.5 秒）點卡片。那次點選只停止捲動（`fling stop`），沒有開詳細頁。慣性停了以後再點，可以開。
  - 在類似影片開的第 2 層詳細頁，暗色區下面畫的是首頁，不是搜尋頁或上一個詳細頁（k、d 的截圖）。關閉後回到搜尋頁，狀態正確。
