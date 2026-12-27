# DEF-ATV-KEY-DIAG2 驗收紀錄（#1106，PR #1108）

- 執行檔：main `9eb2f744` 的 release build。
- 日期：2026-12-27。
- 執行者：qa。
- 租約：appletv，lead 同意 1 次。06:41:55 領，07:07:04 播放結束後歸還。
- 片子：禁谷，電影頁網址，不帶 `ctx_agid`。從頭播，沒有 seek，沒有連播。
- 指令：`tools/nflease.py run --service appletv -- tools/headless.sh <9eb2f744 的執行檔> play <電影頁網址>`。
- log 過濾：寫檔前把 32 個十六進位字元換成 `<kid32>`，並遮掉網址的查詢值與 40 字元以上的字串。
- 結論：驗收 8 要的 log 行都有，原文見第 1 節。license 已釋放。

## 1. log 原文

### 1.1 `init fragment=`（全部，共 3 行）

```
[engine] init fragment=1 track=audio kid=- licensed=0 moov_pssh=0 moov_kids=- src_pssh_kid=25861513 src_pssh_ver=0 stsd_entries=1 stsd=mp4a tenc_kids=-
[engine] init fragment=1 track=video kid=- licensed=0 moov_pssh=0 moov_kids=- src_pssh_kid=faf3a7ee src_pssh_ver=0 stsd_entries=1 stsd=avc1 tenc_kids=-
[engine] init fragment=3 track=audio kid=374708ff licensed=0 moov_pssh=2 moov_kids=25861513 src_pssh_kid=25861513 src_pssh_ver=0 stsd_entries=1 stsd=enca tenc_kids=374708ff
```

- 播放在音訊的 fragment 3 停止。所以影片的加密 init（fragment 3）沒有 log 行。

### 1.2 `first encrypted moof`（全部，共 2 行）

```
[engine] first encrypted moof track=audio seig_moov=0 seig_moov_kids=- seig_moof=0 seig_moof_kids=- sbgp=0
[engine] first encrypted moof track=video seig_moov=0 seig_moov_kids=- seig_moof=0 seig_moof_kids=- sbgp=0
```

- 2 行都在分段 3 之後出現。分段 3 是 init segment 2/11 的第 1 段，也就是第 1 個 cbcs 分段。
- 2 個軌都沒有 `seig`，也沒有 `sbgp`。

### 1.3 `license kids=`

```
[engine] license kids=faf3a7ee:0,25861513:0
```

### 1.4 停止與釋放

```
[engine] init segment from fragment 3: key not in the license
[engine] 這部片有一部分的金鑰不在授權中，已停止播放。
[appletv] license released
[play] engine finished via=exit report_ms=0 release_ms=8
Error: playback stopped: 這部片有一部分的金鑰不在授權中，已停止播放。
```

## 2. 其他 log

```
[appletv] page playables=0 of this movie=0
[appletv] page parameters: caller,locale,pfm,sf,utscf,utsk,v
[appletv] assets from=api
[appletv] playlist cookies have=3/4
[appletv] video 862x466 hdcp=NONE
[appletv] license requested
[appletv] license 1379 bytes
```

- 分段的結構：
  - 影片 1815 段，音訊 1308 段，各有 11 個 init segment。
  - 第 1 個 map 是分段 1～2，沒有加密。
  - 第 2 個 map 從分段 3 開始，是 cbcs。
- 第 1 個畫面在 t=1.071 s。`frames: shown=158 dropped=0`，`span=7.14s`。
- CDM 的 session：開了 3 個，最後的 log 是 `session closed n=0`。
- 播放停止後，視窗留到 t=1500 s，由腳本的 `q` 關閉。

## 3. 檢查項目

| 項目 | 結果 |
|---|---|
| `init fragment=`（全部，含 `track=`、`stsd_entries=`、`tenc_kids`、`src_pssh_kid`） | 有，3 行 |
| `first encrypted moof`（全部，含 `seig_*`、`sbgp`） | 有，2 行 |
| `license kids=` | 有，1 行 |
| log 沒有 32 個十六進位字元 | 0 處。`<kid32>` 也是 0 處，表示程式沒有印出 32 字元的值 |
| license 已釋放 | `[appletv] license released` |
| start 錯誤或 unreleased | 沒有 |
