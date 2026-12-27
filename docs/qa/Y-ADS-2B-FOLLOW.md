# qa：Y-ADS-2B-FOLLOW（#878，PR #975）

- 日期：2026-12-27
- 版本：main 60cf1780 的 release build。這個 commit 包含合併 commit 20b28701。
- 方法：用 `tools/headless.sh` 跑 `omniplay yt-play`，用真的帳號，設 `NFVIEW_UI_LAYOUT=1`。用 `NFVIEW_UI_SCRIPT` 送按鍵。判斷依據是 log，畫面不截圖。

## 1. 決定 222 播放檢查

結果見 `docs/qa/v0.25.0.md` 第 1 節。已登入與未登入的結束碼都是 0，畫格 1153 與 1157。判定：通過。

## 2. 廣告暫停中按略過，正片維持暫停

- 指令：`yt-play hSf_sSSortI 35`。
- 這部影片的廣告每次不同。試了 4 次，第 4 次才有可以略過的廣告：
  - 第 1 次：6.5 s 的廣告，不能略過。
  - 第 2、3 次：沒有廣告。
  - 第 4 次：`ad show n=1/1 skippable=true`。
- 按鍵：第 7 s 按空白鍵暫停，第 8 s 按 `Enter` 略過，第 18 s 再按空白鍵。

| 時間（播放器的 t） | log |
|---|---|
| 5.639 | `ad skip show=5.006`，略過按鈕出現 |
| 7.001 | `pause via=space pos=6.367s` |
| 8.000 | `ad skip hide=6.368 reason=skip via=Enter`，`ad stage over via=skip` |
| — | `playing after retry (attempt 1) start_ms=73` |
| 18.000 | `play via=space pos=0.000s` |
| 18.003 | `clock started (audio playing)` |

- 正片開始後一直停在 0.000 s，到第 18 s 按空白鍵才開始播。正片的時鐘也是這時才開始。
- 廣告的畫格：shown=153，dropped=0，6.87 s。正片的畫格：shown=1496，dropped=6（0.40%）。
- 結束碼 0。
- 判定：通過。

## 3. `yt-play` 停在片中廣告位置時，程式自己結束

- 這項要 1 個片中位置，而且服務的答案是停止。上次的紀錄是 ykSHce1y3xQ 的 204500 ms，答案是停止（`docs/qa/Y-ADS-PLAY-2B.md`）。
- 這次用 `yt-play ykSHce1y3xQ 260` 重做。服務的答案變了：

| 位置 | log |
|---|---|
| 113566 ms | `verdict=play_on`，照常播過 |
| 204500 ms | `verdict=ads n=1`，`the video stops, ads=1` |
| 片中廣告 | `ad show n=1/1 skippable=true`，`ad stage over via=ended`，shown=360，dropped=0 |
| 廣告後 | `the video goes on at 204500 ms` |
| 結束 | `55 s deadline: stop`，結束碼 0 |

- 這次的答案是播廣告，不是停止。所以「停止後結束碼是 1」的路徑沒有走到。
- 片中廣告播完後，正片從 204500 ms 接著播。正片的畫格：廣告前 shown=4909，廣告後 shown=1306，2 段的 dropped 都是 0。
- 判定：未驗證。目前沒有答案是停止的影片。
- 另外發現：時間上限 260 s 只算正片的時間。所以廣告播完後，剩下的 55 s 從 204500 ms 開始算。

## 結論

- 第 1、2 項通過。
- 第 3 項未驗證，原因是服務沒有給「停止」的答案。

## 記錄規則

- log 寫檔前已過濾。只記影片 id、位置、數字。
- 沒有記 cookie、token、`visitorData` 與 URL 參數值。沒有截圖。
