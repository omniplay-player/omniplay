# Y-HOME-CHIPS 驗收（issue #892，PR #901）

- **執行檔：** main `60af0cac` 的 release build。
- **日期：** 2026-12-26
- **判定：** PASS（驗收 6、7）。決定 222 的播放檢查見第 3 節。

## 1. 驗收 6：標籤列的截圖（假資料）

方式：

1. 用主 tree 的 `tools/headless.sh` 執行 `browse --fake tests/fixtures/browse`。
2. 用暫時的 `HOME` 與 XDG 目錄，設 `NFVIEW_UI_LAYOUT=1`。
3. 選設定檔，切到 YouTube，用 `shot=` 存 omniplay 自己的畫面。

結果：PASS。

- 卡片格上方有 1 列標籤：「全部」「料理」「單車」「港口散步」「手作木工」「Quiet Lab」「露營」「老屋翻新」「咖啡」「陶藝」「市集」「鐵道」……
- 第 1 個「全部」是淺色底，其他是深色底。右端有往後的按鈕。
- layout 行是 `items=12 cols=3 … chips=20 chip=0`。
- 截圖不進 repo。

## 2. 驗收 7：真實 cookie，點 2 個標籤，再回到「全部」

方式：

1. 用真的 YouTube 登入資料，在主 tree 的 `tools/headless.sh` 執行 `browse`。
2. 切到 YouTube，按 `↓`、`→` 進入卡片格，按 `↑` 進入標籤列。
3. 按 `→`、`Enter` 選第 2 個標籤。7 s 後再按 `→`、`Enter` 選第 3 個。
4. 再按 2 次 `←`、`Enter` 回到「全部」。

| 步驟 | log | 卡片 |
|---|---|---|
| 首頁 | `youtube chips n=13 selected=0`，`youtube reply page=home cards=19 next=true` | 19 張，續載 20 張 |
| 選第 2 個標籤 | `youtube request page=home more=false chip=true`，`chips=13 chip=1`，`/youtubei/v1/browse status=200`，`cards=22 next=true` | 22 張 |
| 選第 3 個標籤 | `chip=true`，`chips=13 chip=2`，`status=200`，`cards=41 next=false` | 41 張 |
| 回到「全部」 | `youtube request page=home more=false`，`chips=13 chip=0`，`youtube chips n=13 selected=0`，`cards=19 next=true` | 19 張，續載 20 張 |

- 結果：PASS。
- 2 個標籤都換了內容。比較每次回覆後下載的縮圖（只比對縮圖的雜湊鍵）：
  - 首頁 15 個、第 2 個標籤 13 個、第 3 個標籤 14 個。
  - 3 組之間沒有相同的縮圖。
- 每次選標籤，卡片格先顯示骨架（`skeleton=15`），標籤列保留 `chips=13`。
- 回到「全部」重新讀首頁（`more=false`，沒有 `chip=true`）。
- 這個帳號的首頁有 13 個標籤。REQ 第 12.12 節的 [待觀察]（omniplay 的首頁回應有沒有標籤列）：有。

## 3. 決定 222 的播放檢查

`yt-play aqz-KE-bpKQ 20`，沒有廣告，用主 tree 的 `tools/headless.sh`。

| 模式 | 結束碼 | 結果 |
|---|---|---|
| 登入 | 0 | `frames: shown=1028 dropped=101 (8.95%) span=19.53s`，媒體 19574637 bytes，沒有 part 46 |
| 未登入，第 1 次 | 1 | `youtube_jsc: player script protocol changed at step preprocess: time limit 30 s exceeded`，log 是「服務協定改變」 |
| 未登入，第 2 次 | 1 | `[ytbg] error: timeout`，接著是 `YouTube 元件失敗：omniplay-ytbg error: timeout` |
| 未登入，補跑（負載約 35） | 0 | `frames: shown=1116 dropped=37 (3.21%) span=19.76s`，媒體 19574637 bytes |

- 未登入的 2 次，都在送出 SABR 請求前就逾時，媒體是 0 bytes。
- 這時本機負載約 110（1 分鐘平均 111.75、110.79）。佔用 CPU 的是 `java`、`tectonic`、`rustc`、`podman`，不是 omniplay。
- 判斷是負載造成的逾時。#901 沒有改 SABR 與播放的程式。
- 結論：PASS。負載降到約 35 以後補跑未登入 1 次，結束碼 0，有畫面。

## 記錄範圍

log 在寫檔前就過濾。報告只記欄位名稱、數量與狀態碼，不記 cookie、token、網址參數與標籤的 token。真實內容沒有截圖。
