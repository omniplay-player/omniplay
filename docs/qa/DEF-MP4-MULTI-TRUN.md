# DEF-MP4-MULTI-TRUN 等 Apple TV 實測紀錄（#1128、#1114、#1124、#1036）

- 執行檔：main `3fdce1f5` 的 release build。這個 commit 含 `e32c0879`（#1126）與 `bccb3dff`（#1123）。
- 日期：2026-12-27。
- 執行者：qa。
- 租約：appletv，lead 同意 1 次。08:58 領，09:00 歸還。
- 片子：禁谷，電影頁網址，不帶 `ctx_agid`。從頭播 90 秒，沒有 seek。
- log 過濾：寫檔前把 32 個十六進位字元換成 `<kid32>`，並遮掉網址的查詢值與 40 字元以上的字串。
- 結論：第 1 步不通過，我在第 1 步後停止實測。音訊播完 90 秒，但加密段的影片大多沒有顯示，`decode_errors=1`。第 2～4 步沒有做。

## 1. 第 1 步的 log

```
[appletv] page html status=200 bytes=409005
[appletv] page playables=0 of this movie=0
[appletv] assets from=api
[appletv] license requested
[appletv] license 1379 bytes
[ui] t=1.125 ... first frame (control bar shown since the first pass)
[engine] init fragment=3 track=audio kid=374708ff licensed=0 moov_pssh=2 moov_kids=25861513 src_pssh_kid=25861513 src_pssh_ver=0 stsd_entries=1 stsd=enca tenc_kids=374708ff
[engine] key from playlist track=audio tenc=374708ff playlist=25861513
[mp4] traf truns=5 samples=258
[engine] init fragment=3 track=video kid=374708ff licensed=0 moov_pssh=2 moov_kids=faf3a7ee src_pssh_kid=faf3a7ee src_pssh_ver=0 stsd_entries=2 stsd=encv,c608 tenc_kids=374708ff
[engine] key from playlist track=video tenc=374708ff playlist=faf3a7ee
[mp4] traf truns=4 samples=87
[mp4] traf truns=2 samples=2
[video] path=cdm scheme=cbcs segment=3 862x466
[engine] video late at 17.967s: clock stopped until frames are decoded (rebuffering)
[engine] rebuffered in 10 ms
[engine] video fragment 3: bad NAL length; fragment skipped, decoder reset (decode errors=1, in a row=1)
[ui] t=90.001 quit via=Q
[appletv] license released
[cdm] session closed n=0
frames: shown=268 dropped=9 (3.25%) span=88.70s avg_fps=3.01
audio: peak sent to device=0.024 (limited to 1.0)
cdm: nonmono=1 decode_errors=1
```

- 結束碼是 0。沒有 `Error: playback stopped`。
- `[mp4] traf truns=` 共 17 行：
  - `truns=5 samples=258`：14 行。
  - `truns=4 samples=87`：1 行。
  - `truns=3 samples=87`：1 行。
  - `truns=2 samples=2`：1 行。
- `key from playlist`：2 行，音訊與影片各 1 行。

## 2. 各 issue 的項目

| 項目 | 結果 |
|---|---|
| #1128：多個 `trun` 時讀全部的樣本 | 通過。`senc count != trun count` 的錯誤沒有再出現，音訊播完 90 秒 |
| #1114 驗收 1：8 秒後有畫面與聲音 | 不通過（畫面）。聲音：音訊時鐘一直走到 85 秒（`sync t=85.2s`），`audio: peak=0.024`。畫面：90 秒只顯示 268 張，平均每秒 3.01 張。前 8 秒沒有加密，約 190 張，所以加密段約 80 秒只顯示約 78 張 |
| #1114 驗收 1：`decode_errors=0` | 不通過。`decode_errors=1`，`video fragment 3: bad NAL length` |
| #1114 驗收 2：`[audio] stats` 的音量不是 0 | 沒有資料。我沒有設 `NFVIEW_AUDIO_STATS=1`，所以沒有這行。只有 `audio: peak sent to device=0.024` |
| #1114 驗收 2：沒有 aac 錯誤 | 通過。0 行 |
| #1114 驗收 3：`key from playlist` | 通過。音訊與影片各 1 行 |
| `license released` | 通過。歸還後 `nflease.py status` 是 `appletv holder: none` |
| #1124 驗收 7 | `page html status=200 bytes=409005`，`page playables=0 of this movie=0`，`assets from=api`。電影頁的 HTML 有拿到，但沒有 playables |
| #1036 驗收 8 的第 1 次 | 不通過（同 #1114 驗收 1） |
| `np/play/json`、`player-tabs` | log 沒有 |
| 32 個十六進位字元 | 0 處，`<kid32>` 也是 0 處 |
| 網頁版的「繼續觀看」 | 播放前後都是 3 個項目，cursor 與長度相同。禁谷不在裡面 |

## 3. 停止的理由

- lead 的停止條件是 unreleased、start 錯誤、逾時、第 1 步播放停止、8 秒後沒有聲音。這次都沒有發生。
- pm 的條件是第 1 次有解碼錯誤時，不做第 2、3 次。這次有 `decode_errors=1`，加密段的影片大多沒有顯示，所以我停止，並歸還租約。

## 4. #1124 的網頁版電影頁 header（9339，不播放）

- 請求：`GET tv.apple.com/tw/movie/<片名>/<id>`，類型是 Document。開頁 1 次，重新載入 1 次，2 次的值相同。
- `accept`：`text/html,application/xhtml+xml,application/xml;q=0.9,image/jxl,image/avif,image/webp,image/apng,*/*;q=0.8,application/signed-exchange;v=b3;q=0.7`。
- `accept-language`：`en-US,en;q=0.9`。這是測試瀏覽器的語言設定。
- `priority`：`u=0, i`。
- 其他 header 只記名稱：`accept-encoding`、`if-none-match`、`sec-ch-ua`、`sec-ch-ua-mobile`、`sec-ch-ua-platform`、`sec-fetch-dest`、`sec-fetch-mode`、`sec-fetch-site`、`sec-fetch-user`、`upgrade-insecure-requests`、`user-agent`。`cookie` 有送，值不記。
