# DEF-YT-AUTOPLAY-BROWSE 驗收（issue #897，PR #910）

- **執行檔：** main `503ba7d0` 的 release build。
- **日期：** 2026-12-26
- **判定：** 驗收 4、5 與決定 222 的播放檢查 PASS。驗收 6 記為「不能驗證」（lead 決定，#897 留言）。

## 1. 驗收 4：假資料，播放清單播完接著播

- 方式：用主 tree 的 `tools/headless.sh` 執行 `browse --fake tests/fixtures/browse`。用暫時的 `HOME` 與 XDG 目錄。開「播放清單」的 `PLfake4`，播 `vid-090`，按 `End`。
- issue 寫的是 `vid-050`。`vid-050` 的假資料沒有播放清單面板，修正以後也不會接著播（作者在 PR #910 說明，改用 `vid-090`）。用 `vid-050` 實測的結果相同：按 `End` 以後停在播完畫面。

| 步驟 | log | 結果 |
|---|---|---|
| `vid-090` 按 `End` | `back via=ended fullscreen=false (kept)`，`play end id=vid-090 via=ended license released`，`youtube open video=vid-091` | PASS |
| `vid-091` 按 `F` 再按 `End` | `back via=ended fullscreen=true (kept)`，`youtube open video=vid-092`，`vid-092` 也是全螢幕 | PASS |
| `vid-092`（最後 1 部）按 `End` | 停在播完畫面，按 `Q` 以後 `play end id=vid-092 via=quit` | PASS（照舊） |

## 2. 驗收 5：全螢幕時的下一部

| 步驟 | log | 結果 |
|---|---|---|
| 全螢幕，設 `start-delay=6`，按 `Shift`+`N`，載入畫面按 `Esc` | `back via=next-video fullscreen=true (kept)`，`play cancel id=vid-091 via=Esc`，`window restore screen=browse state=normal size=1280x720` | PASS |
| 全螢幕，設 `start-fail`，按 `Shift`+`N` | `play error id=vid-092 (測試注入的啟動失敗。)`，`window restore screen=browse state=normal size=1280x720` | PASS |

2 種情況的截圖都是 1280×720，回到選片畫面記住的一般狀態。

## 3. 驗收 6：真實 cookie

- 方式：用真的 YouTube 登入資料，在主 tree 的 `tools/headless.sh` 執行 `browse`，開「播放清單」。
- 結果：`/youtubei/v1/browse status=200`，`youtube reply page=playlists playlists=0`，畫面是「這裡沒有影片」。
- 選片視窗只從帳號自己的播放清單開清單。這個帳號的回應沒有播放清單，所以不能執行驗收 6。
- 建立播放清單會改帳號的內容，qa 不做。lead 決定：驗收 6 記為「不能驗證」，`playlists=0` 的原因由 Y-PLAYLISTS-OBS 觀察（`docs/qa/Y-PLAYLISTS-OBS.md`）。
- 待確認：網頁版的媒體庫通常有「稍後觀看」與「喜歡的影片」。`playlists=0` 是帳號真的沒有，還是解析沒有讀到，要確認。

## 4. 決定 222 的播放檢查

`yt-play aqz-KE-bpKQ 20`，沒有廣告，用主 tree 的 `tools/headless.sh`。

| 模式 | 結束碼 | 畫面 | 媒體位元組 | part 46 |
|---|---|---|---|---|
| 登入 | 0 | `frames: shown=1136 dropped=8 (0.70%) span=19.61s` | 24481034 | 0 |
| 未登入 | 0 | `frames: shown=1139 dropped=12 (1.04%) span=19.69s` | 19574637 | 0 |

## 記錄範圍

log 在寫檔前就過濾。報告只記欄位名稱、數量與狀態碼，不記 cookie、token 與網址參數。截圖只有假資料，不進 repo。
