# qa 報告：YT-FIRST（YouTube 第 1 部影片）

- **依據：** lead 的 `yt-first-video.md` 第 3 節（2026-12-25）。
- **執行檔：** PR #724（Y-JSC-EJS）的 head `936cb3d8`，用 `git archive` 取出後在本機 release build（帳號實測，決定 191）。這個 head 含 PR #720（DEF-YTBG-BINDINGS）的修正。`omniplay` 與 `omniplay-ytbg`（`--features ytbg`）放在同一個目錄。
- **日期：** 2026-12-25
- **判定：** 部分通過。不跳轉的 60 秒播放 PASS。跳轉 1 次 FAIL：跳轉後約 17～35 秒，服務不再送資料，播放停住。

## 經過

| 時間 | 執行檔 | 結果 |
|---|---|---|
| 08:31 | `origin/Y-PLAY-WIRE` `8b591034` | 輔助程序 `js_error`（`Invalid parameter bindings`），交 DEF-YTBG-BINDINGS（#719） |
| 08:44 | PR #720 `5537e7fc` | `web_po_client_unavailable`：頁面物件的名稱不是 `havuokmhhs-0` |
| 08:50 | PR #720 `20d9b267` | `mint_failed`：`mws` 丟 `SDF:notready`，沒有重試。之後 `n function not found` |
| 09:23 | PR #724 `936cb3d8` | 取得 `po_token`，可以播放。本報告的結果 |

## 方式

- 指令：`yt-play <影片 id> <秒數>`，一律用主 tree 的 `tools/headless.sh`。
- 影片：`ES_jsbC0JRc`（797 秒）。qa 在 YT-OBS 觀察時，它的 `player` 回應沒有 `adPlacements`，所以選它。第 1 部就沒有廣告，沒有試其他影片。
- 跳轉用 `NFVIEW_UI_SCRIPT` 的 `seek=<秒>`。
- log 在寫檔前過濾（查詢字串、cookie 與 token 的值、40 字元以上的字串）。

## 結果

| 項目 | 結果 | 判定 |
|---|---|---|
| 輔助程序 | `po_tokens n=1 lens=[128] ttl_s=21600`，`helper ended after 8362 ms` | PASS |
| 格式 | `[yt-play] video itag=137 height=1080 codec=avc1.640028 audio itag=140 codec=mp4a.40.2` | PASS |
| 不加密路徑 | `[video] service=youtube path=clear scheme=clear segment=1 1920x1080` | PASS |
| 第 1 個畫格 | 從執行指令到第 1 個畫格 12.05 秒（10 秒的那次，用 `epoch` 計算）。其中輔助程序 8.36 秒 | 記錄 |
| 60 秒播放（不跳轉） | 結束碼 0。`frames: shown=1797 dropped=3 (0.17%) span=60.51s avg_fps=29.68` | PASS |
| 影音同步（不跳轉） | `sync (pts - clock, after 1 s): n=1767 mean=-1.2ms p95|err|=3.1ms max|err|=30.3ms; startup max|err|=2.6ms; checkpoints=12 max|err|=9.1ms` | PASS |
| 播放統計 | `stats sent …/api/stats/playback` 1 次，`…/api/stats/watchtime` 2 次 | 記錄 |
| 跳轉 1 次 | 見下一節 | FAIL |
| log 不含值 | cookie 只有名稱與數量。沒有 cookie 值、token、`visitorData`。過濾規則 0 次命中 | PASS |

### 跳轉的失敗

執行 2 次，結果相同：

| 次 | 跳轉 | 跳轉本身 | 之後 |
|---|---|---|---|
| 1 | t=20 秒跳到 300 秒 | `seek first frame pts=300.000s … after 168 ms`，`sync_p95_2s=0.9ms` | 約 35 秒後，音訊的請求開始失敗 |
| 2 | t=20 秒跳到 120 秒 | `seek first frame pts=120.000s … after 250 ms`，`sync_p95_2s=1.1ms` | 播到約 137 秒時，影片與音訊的請求開始失敗 |

失敗的 log（第 2 次）：

```
[youtube_media] request failed: the server sent no data the tracks need
[engine] download video retry 1/3: the server sent no data the tracks need
[engine] video late at 137.302s: clock stopped until frames are decoded (rebuffering)
…
[engine] download video failed after 3 retries: the server sent no data the tracks need; paused (network error)
[engine] paused: 網路中斷，已暫停播放。請檢查網路後按播放繼續。
```

- 停住之後，`[秒數]` 的上限不再計時。2 次都到 `tools/headless.sh` 的 180 秒上限才結束，結束碼 124。
- 不跳轉的 60 秒沒有這個錯誤。所以 qa 判斷問題在跳轉後的 SABR 請求，例如跳轉後的播放位置或已緩衝的範圍。

## 其他

- 帳號：使用者的免費帳號（U2 的 cookie，25 個）。播放會送統計，影片會進帳號的觀看紀錄。
- `po_token` 與跳轉以外的問題已交 lead：參數型別、物件名稱、`mws` 的重試（#719 的留言）。
