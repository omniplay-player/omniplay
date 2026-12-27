# DEF-ATV-PLAYLIST-KID 驗收紀錄（#1114，PR #1115；#1036 驗收 8）

- 執行檔：main `9a1b2942` 的 release build。
- 日期：2026-12-27。
- 執行者：qa。
- 租約：appletv，lead 同意 1 次租約內播 3 次。08:01 領，08:09 歸還。
- 片子：禁谷，電影頁網址，不帶 `ctx_agid`。從頭播，沒有 seek。
- log 過濾：寫檔前把 32 個十六進位字元換成 `<kid32>`，並遮掉網址的查詢值與 40 字元以上的字串。
- 結論：不通過。音訊的 key 改用播放清單的 key 了，但播放在約 7 秒時停止，錯誤是 `senc count 258 != trun count 64`。

## 1. 第 1 次（08:01:01～08:02:45）

```
[appletv] license requested
[appletv] license 1379 bytes
[engine] init fragment=1 track=audio kid=- licensed=0 moov_pssh=0 moov_kids=- src_pssh_kid=25861513 src_pssh_ver=0 stsd_entries=1 stsd=mp4a tenc_kids=-
[engine] init fragment=1 track=video kid=- licensed=0 moov_pssh=0 moov_kids=- src_pssh_kid=faf3a7ee src_pssh_ver=0 stsd_entries=1 stsd=avc1 tenc_kids=-
[ui] t=3.324 ... first frame (control bar shown since the first pass)
[engine] first encrypted moof track=audio seig_moov=0 seig_moov_kids=- seig_moof=0 seig_moof_kids=- sbgp=0
[engine] first encrypted moof track=video seig_moov=0 seig_moov_kids=- seig_moof=0 seig_moof_kids=- sbgp=0
[engine] init fragment=3 track=audio kid=374708ff licensed=0 moov_pssh=2 moov_kids=25861513 src_pssh_kid=25861513 src_pssh_ver=0 stsd_entries=1 stsd=enca tenc_kids=374708ff
[engine] key from playlist track=audio tenc=374708ff playlist=25861513
[engine] 解密或解碼失敗，已停止播放（senc count 258 != trun count 64）。請關閉視窗後重新播放。
[appletv] license released
[cdm] session closed n=0
frames: shown=159 dropped=0 (0.00%) span=7.18s avg_fps=22.01
audio: peak sent to device=0.013 (limited to 1.0)
cdm: nonmono=0 decode_errors=0
Error: playback stopped: 解密或解碼失敗，已停止播放（senc count 258 != trun count 64）。請關閉視窗後重新播放。
```

- `key from playlist`：1 行，只有音訊軌（`tenc=374708ff playlist=25861513`）。影片的加密 init 還沒處理到，所以沒有影片軌的行。
- 這行之後，下一個音訊分段在讀取時停止，錯誤是 `senc count 258 != trun count 64`。
- 畫面只到 7.18 秒（159 張）。8 秒之後沒有畫面與聲音。
- `[audio] stats` 的行：0 行。
- `aac send_packet`、`aac receive_frame` 的錯誤：0 行。
- `decode_errors=0`。
- 停止後有 `[appletv] license released`，CDM 的 session 最後是 `closed n=0`。
- 視窗在播放停止後留到第 90 秒，由腳本的 `q` 關閉。

## 2. 第 2 次（08:07:47～08:09:06）：程序錯誤

- 第 1 次失敗了，照規則不能做第 2 次。我的腳本只檢查 unreleased、`license released` 與第 1 個畫面，沒有檢查播放停止的錯誤，所以第 2 次照常開始。
- 我看到第 1 次的錯誤後，停止了腳本，用 SIGINT 停止第 2 次的播放，再歸還租約。
- 第 2 次的結果和第 1 次相同：
  - 1 行 `key from playlist track=audio`。
  - 同 1 個錯誤 `senc count 258 != trun count 64`。
  - `frames: shown=159`，`span=7.17s`，`decode_errors=0`。
  - 停止後有 `[appletv] license released`。
- 第 2 次的 license 請求成功，服務沒有拒絕（#1036 驗收 8 的第 2 次）。
- 劇的網址（#1036 驗收第 7 點）與選片畫面播 1 集（#1044 第 6、7 項）都沒有做。

## 3. 其他檢查

| 項目 | 結果 |
|---|---|
| 歸還後的 `nflease.py status` | `appletv holder: none`，沒有 unreleased |
| log 沒有 32 個十六進位字元 | 2 次都是 0 處，`<kid32>` 也是 0 處 |
| `np/play/json`、`player-tabs` | 2 次的 log 都沒有 |
| 網頁版的「繼續觀看」 | 播放前後都是 3 個項目，cursor 與長度相同。禁谷不在裡面 |

## 4. 給 lead 與 triage

- [推論] 新錯誤出在音訊第 2 個 init segment 之後的分段。`senc` 的樣本數（258）和 `trun` 的樣本數（64）不同。可能的原因：
  - 1 個 `moof` 內有多個 `traf` 或 `trun`。
  - `senc` 的樣本數算錯。
- 影片軌還沒有讀到加密的 init，所以影片的 key 還沒有驗證。
