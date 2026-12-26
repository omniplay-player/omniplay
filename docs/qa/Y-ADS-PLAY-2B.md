# Y-ADS-PLAY-2B 合併後的檢查（#759，PR #869）

- 版本：main f80684d9（release build，由 git archive 建置）。`OMNIPLAY_YT_ADS` 已拿掉，3 項都不設這個變數。
- 日期：2026-12-26。
- 結論：第 1、2、3 項都 PASS。第 1、2 項是 0.23.0 的出版條件，已先在 #759 回報。

## 第 1 項：決定 222 播放檢查

指令：`yt-play aqz-KE-bpKQ 20`。

| 狀態 | 結束碼 | 畫面 | part 46 |
|---|---|---|---|
| 已登入 | 0 | shown=1139 dropped=15（1.30%） | 0 |
| 未登入（暫時 HOME） | 0 | shown=1155 dropped=2（0.17%） | 0 |

## 第 2 項：廣告影片

| 狀態 | 影片 | 秒數 | ads | 片頭廣告 | `ad_break` | 正片畫面 | 結束碼 |
|---|---|---|---|---|---|---|---|
| 已登入 | hSf_ | 60 | real=2 | 播完，shown=178 | 無 | 3530 | 0 |
| 已登入 | awUH | 60 | forecast_only=1 | 無 | 無 | 3409 | 0 |
| 未登入 | hSf_ | 60 | real=2 | 播完，shown=360 | 無 | 3080（dropped 10.57%） | 0 |
| 未登入 | awUH | 60 | real=2 | 播完，shown=144 | 無 | 3536 | 0 |
| 已登入 | ykSH | 200 | real=2 | 播完，shown=144 | 113566 `play_on`；204500 `stop` | 4748 | 1 |

- 有片頭廣告的 4 次都是 `ad stage over via=ended`，之後正片接著播。
- ykSH 的 113566 是 `play_on`，照常播過。
- ykSH 的 204500 是 `stop`。播放在約 198 s 停止，沒有播過位置。畫面顯示「這部影片有片中廣告，播放器還不支援」，結束碼 1。這是預期的行為。
- 5 次都沒有 HTTP 500、`unsupported format`、`請求失敗`。
- 未登入 hSf_ 的 dropped 10.57%，當時負載約 25。

## 第 3 項：選片畫面的控制列

- 方法：`tools/headless.sh` 開 `omniplay browse`（已登入）。用 `NFVIEW_UI_SCRIPT` 操作：
  1. 切到 YouTube，搜尋 `hSf_sSSortI`。
  2. 開詳細頁，按 Enter 播放。
  3. 在廣告中與廣告後，各按 `→`、`5`、`>`、`A`，再按右鍵開選單。
- 解碼後的畫面不截圖。判斷依據是 log 的控制列版面（`NFVIEW_UI_LAYOUT=1`）與按鍵結果。
- 廣告：1 則，15.015 s，`ad show n=1/1 skippable=true`。`t=5.820 ad skip show=5.006`，略過按鈕在 5 s 後出現。沒有按略過，廣告播完（`via=ended`，shown=360）。

| 操作 | 廣告中 | 廣告後（正片） |
|---|---|---|
| `→`（跳轉 10 s） | `key blocked via=right reason=ad`（3 次） | `seek via=right target=14.674 from=4.674` |
| `5`（跳到 50%） | `key blocked via=5 reason=ad`（2 次） | 沒有測 |
| `>`（加快） | `key blocked via=> reason=ad`（3 次） | `speed pick 1.25 via=>` |
| `A`（音軌與字幕面板） | `key blocked via=A reason=ad`（6 次） | `menu panel open`，再按一次 `menu panel closed via=A` |
| 右鍵選單 | `items=pause,fullscreen,back`，沒有「音軌與字幕」 | `items=pause,tracks,fullscreen,back` |

- 廣告中的控制列版面有 `ad_label=466,1014..675,1042` 與 `ad_skip=1716,910..1896,950`。正片的版面沒有這 2 項。
- 結果：廣告中不能跳轉，不能開速度選單、音軌與字幕面板，右鍵選單沒有音軌與字幕。廣告標示與略過按鈕有顯示。正片恢復後，這些操作都正常。
- 腳本最後的 `q` 只離開播放器，沒有關掉選片畫面，所以 200 s 時由 `tools/headless.sh` 結束（結束碼 124）。這是腳本的問題，和產品無關。
- 正片的 20 s 內 dropped 26.02%（shown=1126）。腳本在這段時間跳轉 2 次，並把速度調到 1.5 倍。這次只看控制列，畫面的流暢度不列入判斷。

## 記錄規則

- log 寫檔前已過濾。只記欄位名稱、itag、長度、數量、狀態碼、影片 id。
- 沒有記 cookie、token、`visitorData` 與 URL 參數值。沒有截圖。
