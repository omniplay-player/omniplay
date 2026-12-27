# DEF-MP4-MULTI-TRUN：triage 的補充

triage，2026-12-27。根因與技術段落以 lead 的 `lead-1114-multi-trun.md` 為準：`src/mp4.rs` 的 `fragment_samples_with` 在每個 `traf` 只讀第 1 個 `trun`。本文只列 lead 段落以外的 3 點。只讀程式（main `67679b9e`）與 qa 的紀錄（`docs/qa/DEF-ATV-PLAYLIST-KID.md`），沒有播放，沒有送請求。

## 1. 258 是整個分段的樣本數

- 音訊第 3 個分段從 8.056 s 開始，第 4 個從 14.047 s 開始，長 5.991 s。
- AAC 1 個樣本是 1024 個取樣點。258 × 1024 / 44100 = 5.990 s，和分段長度相同。
- 所以 `senc` 的 258 涵蓋整個分段，`trun` 的 64 只是第 1 段。這和 lead 的 64 × 4 + 2 相符。
- 取樣率沒有在 log 中確認。用 48 kHz 算是 5.50 s，和分段長度不合，所以 44.1 kHz 比較可能。[推論]

## 2. 沒有加密的分段會靜靜丟掉樣本

- `crypto` 是 `None` 時，程式不讀 `senc`，直接 `continue`（`src/mp4.rs` 554 行）。所以沒有加密的分段不會停止。
- 這時第 2 個以後的 `trun` 的樣本不會進入清單，也沒有錯誤訊息。
- 這部片前 2 個分段（8 s）沒有加密。它們有沒有多個 `trun`，log 不能確認。[待觀察]
- 建議 lead 的驗收第 1 點加 1 項測試：沒有加密、1 個 `traf` 有 2 個 `trun`（3 個加 2 個樣本）：結果有 5 個樣本，沒有丟掉。
- 建議加 1 行 log：1 個 `traf` 有 2 個以上的 `trun` 時，每軌第 1 次印 `[mp4] traf truns=<n> samples=<n>`。只印數量。qa 可以從這一行確認前 8 s 有沒有多個 `trun`。

## 3. Apple TV 實測時的聲音檢查

- 這次 `[audio] stats` 是 0 行，所以前 8 s 的聲音不能從 log 判斷。
- 建議合併後的 Apple TV 實測照 #1114 補充 1 第 3 點：8 s 之後的 `[audio] stats` 3 行音量不是 0，log 沒有 `aac send_packet`、`aac receive_frame`。
- 影片也還沒讀到加密分段。影片的分段也可能有多個 `trun`，這次的修正一起處理。
