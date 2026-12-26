# APPLETV-PLAY 驗收（issue #1036，PR #1058 與 Redo PR #1088；含 #1062 驗收第 7 點）

## 第 2 次驗收：main `68adaa19`（Redo 合併後）

- 片子：「禁谷」（`umc.cmc.26o403koqo2klixc0jtqy6tmc`），電影頁網址，不帶 `ctx_agid`。
- 租約：qa 自己領 `--service appletv` 租約（APPLETV-PLAY-REDO，到 05:19）。播完已歸還。
- 播放：`tools/nflease.py run --service appletv -- tools/headless.sh omniplay play <網址>`，用 `60:key=q` 停止。
- 結果：第 1 次播放 8 秒後停止，結束碼 1。照 #1036 的規則，先回報 lead，沒有領第 2 次租約。

### 結果

| 項 | 結果 | 判定 |
|---|---|---|
| 1. `from=page`，播正片 | `from=api`。`page playables=0 of this movie=0` | FAIL |
| 2. 2 把 key 都可用，沒有解碼錯誤，畫面不超過 864×432 | 第 3 個分段 `key not in the license`，停止播放 | FAIL |
| 3. `license requested` 與 `license released`，沒有 `unreleased` | 2 行都有。`nflease.py status` 沒有未釋放的記錄 | PASS |
| 4. 連播 2 次 | 沒有做（等 lead） | 未驗 |
| 5. 1 個 `Cdm` 開 2 個 session，2 把 key 都可用，停止後都關閉 | 開了 2 個 session，license 只送 1 次。停止後 session 都關閉 | FAIL（key） |
| 6. 不送 `np/play/json` 與 `player-tabs`，「繼續觀看」不更新 | log 沒有這 2 種請求。「繼續觀看」播放前後相同 | PASS |
| 7. `episode`、`show` 的網址被拒 | 沒有做（等 lead） | 未驗 |
| 8. 先記「繼續觀看」再播 | 播放前已記，測試沒有登出 | PASS |

### log 摘要

```
[appletv] web token ok=1
[appletv] region=tw
[appletv] page playables=0 of this movie=0
[appletv] page parameters: caller,locale,pfm,sf,utscf,utsk,v
[appletv] assets from=api
[appletv] playlist cookies have=3/4
[hls] master: 99 variants; video 862x466 avc1.64001f,mp4a.40.2 2640 kbit/s; audio 11 (…); subtitles 95; encryption cbcs
[appletv] video 862x466 hdcp=NONE
[cdm] session opened n=1 (message type 0, 2054 bytes)
[appletv] license requested
[cdm] session opened n=2 (message type 0, 2054 bytes)
[appletv] license 1599 bytes
[video] path=cdm scheme=clear segment=1 864x486
[engine] hls video segment 3 after EXT-X-DISCONTINUITY: EXTINF start 8.008s, tfdt 240.000s, shift -231.992s
[engine] init segment from fragment 3: key not in the license
[engine] 這部片有一部分的金鑰不在授權中，已停止播放。
[cdm] session opened n=3 (message type 0, 2134 bytes)
[cdm] session closed n=2
[appletv] license released
[cdm] session closed n=1
[cdm] session closed n=0
frames: shown=158 dropped=0 (0.00%) span=7.14s avg_fps=21.99
cdm: nonmono=0 decode_errors=0
```

- 媒體播放清單有 1815 個分段，長 7779.6 s。第 1、2 個分段（8 s）沒有加密，第 3 個分段起是 `cbcs`，共 11 個 init segment。
- 前 8 s 沒有加密的部分有畫面（158 幀），第 1 個加密的分段就停止。
- license 只送 1 次（1599 bytes）。影片與音訊的 2 個 session 都開了，但第 3 個分段的 key 不在這份 license 中。
- 停止後開了第 3 個 session（2134 bytes），沒有送 license，之後全部關閉。
- 片長 7779.6 s，遠長於預告片。**[推論]** 這份清單是正片。只播到沒有加密的前 8 s，畫面內容沒有確認。

### 「繼續觀看」（9339，qa 用 `tools/cred_browser.py` 開關）

`uts/v3/shelves/uts.col.ChannelUpNext.tvs.sbd.4000`，播放前與播放後都是 3 項，id、位置、片長都相同。「禁谷」不在清單中。

| 項 | 位置（s） | 片長（s） | 看完 |
|---|---|---|---|
| 1 | 326 | 3171 | 否 |
| 2 | 0 | 3527 | 否 |
| 3 | 0 | 3504 | 否 |
