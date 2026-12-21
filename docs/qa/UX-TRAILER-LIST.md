# qa 報告：UX-TRAILER-LIST

- **Issue：** #423（PR #425）。
- **合併 commit：** `4056bf07`（0.7.0）。執行檔用 `git archive` 取出後 build，31826016 bytes，和 platform 的報告相同。
- **舊執行檔：** `097e4957`（UX-DETAIL-COLLECTION-NF 合併），用來比較驗收 2。
- **日期：** 2026-12-21
- **方式：** issue #423 的驗收 1～3。`browse --fake` 11 次。
- **執行環境：** 每次用新的暫時 `HOME` 與 4 個 `XDG_*`。開視窗的指令加主 tree 的 `tools/headless.sh`。設 `OMNIPLAY_NO_AUDIO=1` 與 `NFVIEW_UI_LAYOUT=1`。視窗 1280x720。假資料取自 `4056bf07` 的 `tests/fixtures/browse`。只用假資料與公開測試內容，沒有送服務的請求。
- **開詳細頁：** 選設定檔，搜尋完整片名，按 `Enter`（`2:key=enter;4:key=slash;5:text=<片名>;7:key=enter;8:key=enter`）。
- **截圖：** 只在 qa scratchpad，判讀後刪除。
- **11 次的結束碼都是 0。** `panic`、`unknown action` 與 `script: bad` 都是 0 行。

| 次 | 片 | 操作 |
|---|---|---|
| L | 89405（影集，4 個預告） | 滾輪往下 10 格，截圖，點第 3 個項目（817,424），第 20 秒 `Esc`，截圖 |
| K | 89405 | `Tab`、`Tab`、`→`、`→`，截圖，`Enter`，第 20 秒 `Esc` |
| E | 89405 | `Tab`、`Tab`、`→`、`Enter`（第 2 個，加密），第 24 秒 `Esc` |
| P | 89405 | `Tab`、`Tab`、`Enter`（第 1 個），播到結尾，第 95 秒截圖 |
| M | 89405 | 在播放鍵按 `Enter` 播主片，第 17 秒 `Esc`，滾輪往下 10 格，截圖 |
| o×6 | 89401、89403、89404，新舊執行檔各 1 次 | 開詳細頁，截圖，滾輪往下 10 格，截圖 |

## 結果：PASS（假資料）。Netflix 實測待租約

| 條件 | 結果 |
|---|---|
| 1. 4 個預告：項目數與順序 | PASS。開啟時 `layout trailer id=89405 section=yes item=172,849,242,165 focus=other items=4 at=0`。L 截圖：4 個項目排成 3、1，標題依序是「預告片」「第 1 季預告」「幕後花絮：拍攝現場的一天，這…」「角色介紹」 |
| 1. 點第 3 個播第 3 個 | PASS。L：`play request trailer title=89405 index=2`、`[fake] trailer id=90089453 content=clear`、`[trailer] clear`、`[video] path=libav scheme=clear` |
| 1. 回詳細頁焦點在第 3 個 | PASS。L：`Esc` 後 `trailer end reason=back`、`back from trailer id=89405 focus=trailer`，最後一行 `item=696,342,242,165 focus=trailer items=4 at=2` |
| 1. 鍵盤 | PASS。K：`details focus=trailer index=1`、`index=2`，截圖焦點框在第 3 個。`Enter` 播 `index=2`（`id=90089453`）。`Esc` 回來 `at=2` |
| 2. 1 個預告 | PASS。89401、89404：新舊的截圖 a、b 都逐位元相同。最後一行 layout 相同，沒有 `items=` |
| 2. 沒有預告 | PASS。89403：`section=no item=-`，新舊的 layout 行與截圖都相同 |
| 3. `DetailModal` 每頁 1 次 | PASS。L、K、E、P、M 的 `[fake] detailmodal` 都是 1 行 |
| 3. 播完主片回來，清單仍在，不重送 | PASS。M：`play end id=89405101 via=Esc license released`、`back from play id=89405`，之後 `items=4 at=0`。截圖和 L 開啟時相同。`[fake] detailmodal` 仍是 1 行 |

- 89404 捲動中途的 layout 行有 1 px 的差異（例如 `943` 與 `942`）。行數是 58 與 59。這是捲動動畫的取樣時間不同。開始的 `949`、結束的 `523` 與截圖都相同。
- 驗收 3 寫「沒有 `DetailModalTrailers`」。lead 決定 141 補充改成有 `supplementalVideosList` 時送 1 次。假目錄的 5 次 log 沒有 `trailers` 或 `supplemental` 的行，請求順序只由 platform 的單元測試 `detail_more_trailers` 檢查。Netflix 的請求要在租約實測確認。

## 其他項目

| 項目 | 結果 |
|---|---|
| 加密的預告（E，第 2 個） | `[fake] trailer id=90089452 content=encrypted`、`[trailer] encrypted`、`license request id=trailer`。`Esc`：`play end id=trailer via=Esc license released release_ms=6`，再 `trailer end reason=back`。回來 `at=1` |
| 播到結尾（P，第 1 個） | `trailer end reason=eof`、`back from trailer id=89405 focus=trailer`，回來 `at=0`。`no license` |

## platform 記的「播完約 13 秒才回詳細頁」

qa 判定：沒有延遲。platform 比較了 2 個不同的時鐘。

- `[ui] t=` 是播放畫面的時鐘，從預告開始時算起。`[browse] t=` 是 browse 的時鐘，從程式啟動時算起。
- P 的 log：
  - `[browse] t=11.001 play request trailer`，同一行的 `epoch=1797846732.203`。所以 browse 的 t=0 是 epoch 1797846721.202。
  - `[ui] t=0.278 epoch=1797846733.269 first frame`。所以播放畫面的 t=0 是 epoch 1797846732.991，也就是 browse 的 t=11.789。
  - `[ui] t=60.755 trailer ended pos=59.961` 換成 browse 的時鐘是 t=72.544。
  - `[browse] t=72.549 play end id=trailer via=ended`、`trailer end reason=eof`。
- 從預告結束到回詳細頁是 5 ms。REQ-UX-072 (3) 的 2 秒內成立。
- 預告長 60 秒（`duration 60.000s`），從 browse t=11.78 開始播。platform 第 63、70 秒的截圖還在播預告，和這個時間相符。

## Netflix 實測（待租約）

- 要確認：`[catalog] trailers` 行的鍵名與項目數（網頁版：81697769 有 2 個 node，`docs/qa/NF-OBS-TL141.md`）、`DetailModal` 與 `DetailModalTrailers` 每頁各 1 次、項目標題與長度。
- 預告的播放要等 DEF-TRAILER-MANIFEST 修好。
- 和 DEF-TRAILER-MANIFEST 的診斷一起向 lead 申請。結果加在本報告。

## 其他

- 驗收 4（單元測試、build、test、clippy、regress、PR check）由 platform 驗證，見 `docs/test-reports/UX-TRAILER-LIST.md`（合計 1030 passed，failed 0）。
