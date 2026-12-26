# DEF-ATV-KEY-DIAG 驗收（issue #1096，PR #1098）

- 版本：main `c12d99f9`，release 建置。
- 租約：lead 同意這 1 次。qa 領 `--service appletv` 租約（DEF-ATV-KEY-DIAG，到 06:01），播完已歸還。
- 片子：「禁谷」（`umc.cmc.26o403koqo2klixc0jtqy6tmc`），電影頁網址，不帶 `ctx_agid`。播 1 次，不連播。
- 播放：`tools/nflease.py run --service appletv -- tools/headless.sh omniplay play <網址>`。05:51:24 開始，05:52:34 結束，結束碼 1。
- log 寫檔前，把 32 個十六進位字元的字串換成 `<kid32>`。結果是 0 個，所以 log 沒有 key id 本身。

## 結果

| 項 | 結果 |
|---|---|
| 新的 log 行 | `init fragment=` 有 3 行，`license kids=` 有 1 行 |
| `license kids usable=` | 沒有這一行。程式印的是 `license kids=`（lead 補充 1） |
| 播放 | 第 1 個加密的分段停止：`key not in the license` |
| license | `license released`，`nflease.py status` 沒有未釋放的記錄 |
| unreleased、start 錯誤 | 都沒有 |

## log 原文

```
[appletv] page playables=0 of this movie=0
[appletv] page parameters: caller,locale,pfm,sf,utscf,utsk,v
[appletv] assets from=api
[appletv] playlist cookies have=3/4
[hls] master: 99 variants; video 862x466 avc1.64001f,mp4a.40.2 2640 kbit/s; audio 11 (en,de,es-419,es-ES,fr-CA,fr-FR,it,ja,pl,pt-BR,tr); subtitles 95; encryption cbcs
[appletv] video 862x466 hdcp=NONE
[engine] hls playlist.m3u8: 1308 segments (0 with EXT-X-BYTERANGE, 10 after EXT-X-DISCONTINUITY), 7780.072s, 11 init segments 9524 bytes
[cdm] session opened n=1 (message type 0, 2134 bytes)
[appletv] license requested
[cdm] session opened n=2 (message type 0, 2134 bytes)
[appletv] license 1379 bytes
[engine] init fragment=1 kid=- licensed=0 moov_pssh=0 moov_kids=- src_pssh_kid=faf3a7ee src_pssh_ver=0
[engine] init fragment=1 kid=- licensed=0 moov_pssh=0 moov_kids=- src_pssh_kid=faf3a7ee src_pssh_ver=0
[engine] init fragment=3 kid=374708ff licensed=0 moov_pssh=2 moov_kids=25861513 src_pssh_kid=faf3a7ee src_pssh_ver=0
[engine] init segment from fragment 3: key not in the license
[engine] license kids=faf3a7ee:0,25861513:0
[engine] 這部片有一部分的金鑰不在授權中，已停止播放。
[cdm] session opened n=3 (message type 0, 2134 bytes)
[cdm] session closed n=2
[appletv] license released
[cdm] session closed n=1
[cdm] session closed n=0
frames: shown=158 dropped=0 (0.00%) span=7.13s avg_fps=22.03
cdm: nonmono=0 decode_errors=0
Error: playback stopped: 這部片有一部分的金鑰不在授權中，已停止播放。
```

## 讀法（給 lead，只整理 log，不判定 H1～H3）

- `fragment=1` 的 2 行：前 2 個沒有加密的分段（音訊與影片各 1），沒有 key id。
- `fragment=3`：第 1 個加密的分段。它的 key id 雜湊是 `374708ff`。moov 有 2 個 `pssh`，Widevine 的 key id 雜湊是 `25861513`。
- license 有 2 把 key：`faf3a7ee` 與 `25861513`，狀態都是 0。`faf3a7ee` 和清單的 PSSH（`src_pssh_kid`）相同。
- 分段用的 `374708ff` 不在 license 中，也不是 moov 的 Widevine `pssh` 寫的 key id。
- 和上次（`68adaa19`）相比，這次的 license 是 1379 bytes（上次 1599），session 的訊息是 2134 bytes（上次 2054）。
