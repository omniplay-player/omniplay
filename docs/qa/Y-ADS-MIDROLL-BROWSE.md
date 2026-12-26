# Y-ADS-MIDROLL-BROWSE 驗收（#951，PR #970）

- 版本：main 731af7c3（release build，由 git archive 建置）。
- 日期：2026-12-26。
- 視窗：一律用 `tools/headless.sh`。選片畫面用 `NFVIEW_UI_SCRIPT` 操作，判斷依據是 log。
- 結論：
  - 第 1 項 PASS。
  - 第 2 項：離開後再開同一部，從離開的位置續播，PASS。但 log 沒有離開時送出的統計，見第 2 項的說明。
  - 第 3 項：片中廣告的路徑沒有執行到，2 個位置都是 `play_on`。照規定不算 FAIL。

## 播放前的觀看位置

- 搜尋結果的卡片沒有帶觀看位置。
- 每部影片第 1 次的 log 都是 `youtube play request start=0`：CcLosiGwavs 與 ykSHce1y3xQ 都是。

## 第 1 項：決定 222 播放檢查

指令：`yt-play aqz-KE-bpKQ 20`。

| 狀態 | 結束碼 | 畫面 |
|---|---|---|
| 已登入 | 0 | shown=1161，dropped 0 |
| 未登入（暫時 HOME） | 0 | shown=1158，dropped 2（0.17%） |

## 第 2 項：沒有廣告的影片，離開後再開

- 選片畫面搜尋 `aqz-KE-bpKQ`。第 1 個結果是 CcLosiGwavs，不是 aqz-KE-bpKQ。
- CcLosiGwavs 的 4 次播放都沒有廣告的 log，所以用這部測試。

### 用 `Esc` 離開（noad-1、noad-2）

- 播放中按 `Esc` 不會離開播放器。按 4 次，每次只顯示控制列（`bar shown`）。
- 原因：`src/ui.rs` 的 `escape_key` 在視窗播放時不做任何事。headless 的視窗是視窗模式（`state=maximized`），不是全螢幕。
- `docs/usage.md` 第 648 行寫「按 Esc 或「返回」結束播放後，視窗回到詳細頁」。說明和程式不同。
- 視窗模式的 `Esc` 要怎麼做，交 lead 與 pm 決定。#970 沒有改 `ui.rs`，所以這不是 #970 的改動。

### 用 `q` 離開（noad-3）

| 步驟 | log | 位置 |
|---|---|---|
| 第 1 次播放 | `play request start=0` | 從 0 s 開始 |
| 按 `q` 離開 | `back via=Q`，`play end id=CcLosiGwavs via=Q` | 57.959 s（`player_time_ms 57417`） |
| 回到詳細頁，按 Enter | `play request start=57` | 從 57 s 開始 |
| 續播 | `seek done target=57.000 first_pts=57.000 resume_ms=126` | 第 1 個畫格在 57.000 s |
| 再按 `q` 離開 | `back via=Q` | 12.054 s 後 |

- 續播的位置和離開的位置差 0.959 s。這項 PASS。
- 統計的送出：
  - 第 1 次播放送了 `stats/playback` 1 次與 `stats/watchtime` 3 次。最後 1 次 `watchtime` 在離開前 33.8 s。
  - 按 `q` 以後，log 沒有 `stats sent` 或 `stats failed`。第 2 次播放離開後也一樣。
  - f80684d9 的選片畫面 log（Y-ADS-PLAY-2B 第 3 項）也一樣，離開後沒有 `stats sent`。所以這不是 #970 新出現的情況。
  - 所以續播的位置是選片畫面在程式中記的位置。log 不能證明離開時的最後統計有送到服務。
- 另開 1 個新的選片畫面程序（noad-4）再播同一部，log 是 `play request start=0`。原因是搜尋卡片沒有帶觀看位置。所以這次不能用服務端的位置確認。

## 第 3 項：選片畫面播 ykSHce1y3xQ（已登入）

- 已登入，2 次載入，每次播到約 239 s 後按 `q`。

| 執行 | 片頭廣告 | 113566 | 204500 | 正片畫面 | 結束碼 |
|---|---|---|---|---|---|
| mid-1 | 1 則，播完（`via=ended`），shown=144 | `play_on` | `play_on` | 5727，239.13 s | 0 |
| mid-2 | 1 則，播完（`via=ended`），shown=144 | `play_on` | `play_on` | 5721，238.90 s | 0 |

- 2 次的 `ads` 都是 `forecast_only=0 real=2 breaks=56 unknown=0`。
- 2 個位置的回應都是 `play_on`：沒有可以播的片中廣告，正片沒有停。
- 2 次都沒有 `midroll index=`、`not known`、`MIDROLL_MSG`。片中廣告的路徑沒有執行到。
- 「片中廣告中按 `Esc`」要先有片中廣告才能測。這次沒有測到。
- 和 yt-play 不同：同一天 6c5bc247 的 yt-play 4 次都是 204500 `stop`，原因是回應中有 ABOVE_FEED 項目。這次選片畫面的 2 次都是 `play_on`。這次的回應有沒有 ABOVE_FEED 項目，log 沒有寫。
