# qa 報告：DSN-SYNC-1（第 1 次，暫停中）

- **步驟：** `docs/triage/DSN-SYNC-1/README.md` 第 3 節。
- **版本：** `~/.local/opt/omniplay-dev/c77e354/omniplay`（sha256 開頭 `8c62d13dc6a7abf8`）。
- **片子：** DEF-DSN-MULTIMAP 那一集。
- **租約：** lead 發的 Disney+ 租約（`DSN-SYNC-1`，`w1A:p8`）。播放經 `tools/nflease.py run --service disney` 與主 tree 的 `tools/headless.sh`。
- **日期：** 2026-12-16
- **狀態：** 只完成第 1 次。lead 在 17:02 要求暫停，qa 在 17:03:03 歸還租約，第 2、3 次沒有開始。使用者看完後，lead 重新發租約，qa 再做第 2、3 次。

## 和使用者的播放重疊

- 使用者從 16:36:39 起在 `w1A:pBD` 播 Disney+（PID 9663）。lead 誤收使用者的租約，16:52 又發給 qa，所以 2 路同時播放。
- 第 1 次的播放時間是 16:53:17～16:58:23，全程和使用者的播放重疊。
- 2 路播放同時占用本機的 CPU、GPU 與網路。第 1 次的數字（特別是 fps）可能受影響。

## 第 1 次：不切音軌，約 300 秒（`304:key=q`）

- 結束：exit 0，用 `key=q` 結束，有結束報告。`license released` 1 次。
- 搜尋 `summary.txt` 與 `sync.tsv`：`rg 'eyJ|Bearer|hmac=|psid=|aid=|did=|@'` 0 筆。

`summary.txt`（播放清單的檔名換成 `<playlist>`）：

```
--- engine report (end of play)
frames: shown=2700 dropped=0 (0.00%) span=298.45s avg_fps=9.04
sync (pts - clock, after 1 s): n=2676 mean=-0.4ms p95|err|=0.5ms max|err|=24.2ms; startup max|err|=3.5ms; checkpoints=53 max|err|=2.8ms
clock: audio; output latency=20.5ms (cpal timestamp)
audio: peak sent to device=0.496 (limited to 1.0)
queues max: frames=8/8 video_frag=2/2 audio_frag=2/2 pcm=0.992s/1s
cdm: nonmono=0 decode_errors=0
--- events
[engine] hls <playlist>: 515 segments (0 with EXT-X-BYTERANGE, 4 after EXT-X-DISCONTINUITY), 4061.057s, 5 init segments 4055 bytes
[engine] hls <playlist>: 515 segments (0 with EXT-X-BYTERANGE, 4 after EXT-X-DISCONTINUITY), 4061.333s, 5 init segments 3065 bytes
[video] path=cdm scheme=cenc segment=1 1280x720
[engine] output latency 21.2 ms (cpal timestamp)
license released
--- pts-clock per checkpoint: t_s err_ms (sync.tsv)
n=53 mean=-0.4ms max|err|=2.8ms at t=232.3s first5_mean=-0.4ms last5_mean=-0.4ms
--- |pts-clock| over 5 ms
--- PipeWire (pw.tsv): samples, node.latency values, max reported latency
327
    327 512/48000
0
```

`sync.tsv`（t_s err_ms）：

```
8.0 -0.2
10.0 -0.4
16.0 -0.3
20.0 -0.5
25.0 -0.4
32.1 -0.4
35.0 -0.3
40.1 -0.4
48.1 -0.4
56.1 -0.4
64.1 -0.3
72.1 -0.5
75.0 -0.4
80.1 -0.4
88.1 -0.4
90.0 -0.7
96.1 -0.4
100.0 -0.9
105.0 -0.4
112.1 -0.4
115.0 -0.4
120.1 -0.4
128.1 -0.1
136.2 -0.3
140.0 -0.3
145.0 -0.4
152.2 -0.5
160.2 -0.4
168.2 -0.4
170.0 -0.3
176.2 -0.4
184.2 -0.3
185.0 -0.4
192.2 -0.4
195.0 -0.4
200.2 -0.3
208.2 -0.2
210.0 -0.4
216.2 -0.3
220.0 -0.3
225.0 -0.4
232.3 -2.8
240.3 -0.3
248.3 -0.5
250.0 -0.3
256.3 -0.4
264.3 -0.4
265.0 -0.4
272.3 -0.4
275.0 -0.4
280.3 -0.4
288.3 -0.4
296.3 -0.4
```

## qa 的觀察（判讀由 triage 做）

- `avg_fps=9.04`：298 秒顯示 2700 格，`dropped=0`。triage 用公開內容驗證時是 60 秒 1487 格（約 24.8 fps）。這次和使用者的播放重疊，qa 不確定 fps 低是否因為 2 路同時播放。第 2 次以後在只有 1 路播放時再看。
- 同步：53 個檢查點都在 ±3 ms 內，沒有隨時間變大。
- 進度回報照舊回 HTTP 400（DEF-DSN-PROGRESS，還沒修）：`progress: HTTP 400` 11 次，開始、heartbeat、結束事件都沒有送出。播放沒有停止。log 的訊息寫「已停止播放」，和實際不符（DEF-DSN-PROGRESS 的範圍）。
