# qa 報告：DEF-TRAILER-MANIFEST（issue #387，UX-TRAILER-BTN 驗收 (8)）

- **合併 commit：** `8dc9cf7b`（PR #428）。執行檔是 main `c747b9ab`（含 `8dc9cf7b`），用 `git archive` 取出後 build，31836944 bytes，和 platform 的 DEF-DETAIL-RIGHTCOL-NF 報告相同。
- **日期：** 2026-12-21
- **租約：** `QA-BATCH-1221`（lead 發，23:25～00:25）。
- **指令：** `tools/nflease.py run -- tools/headless.sh <執行檔> browse`（b2）與 `... play <id>`（n2）。設定目錄由 omniplay 自己讀，qa 沒有讀。不截圖。設 `OMNIPLAY_NO_AUDIO=1`。
- **使用者的程序：** 每次開始前看使用者 browse 的 log 最後 5～8 行，在首頁，沒有播放。
- **腳本的保護：** 同 `docs/qa/DEF-TRAILER-NOID.md`。b1 在預告的 `Enter` 前停止（見「其他」），沒有送播放請求。

| 次 | 時間 | 片 | 操作 |
|---|---|---|---|
| b2 | 23:26 | 83162991（電影） | 搜尋片名，開詳細頁，`Tab` 2 次到預告，`Enter`。第 42 秒 `Esc` 回詳細頁，再關閉 |
| n2 | 23:32 | 81697769 的 1 集（影集） | `play <集 id>`，第 60 秒 `q` |

## 結果：PASS

| 項目 | 結果 |
|---|---|
| 預告開始播放，`[nfsource] video streams` | PASS。`[nfsource] video streams: h264 heights [270, 342, 432, 540, 720, 1080], chosen 1080` |
| 不加密，走 libav | PASS。`[engine] trailer: no encryption signal in the manifest and the init segments: video through libav, no license`、`[trailer] clear`、`[video] path=libav scheme=clear segment=1 1920x1080` |
| license 0 次 | PASS。b2 的 `license request` 0 行。`Esc`：`play end id=trailer via=Esc no license` |
| 播完回詳細頁 | PASS。`trailer end reason=back`、`back from trailer id=83162991 focus=trailer` |
| UX-TRAILER-BTN (8)「接著播 1 集正片沒有 E123」 | PASS。n2：`license ok: 2 usable key(s)`，第 60 秒 `quit via=Q`，`license released`。`E123`、`Quota`、`LEASE WARN`、`panic` 0 行 |
| review N1（加密預告） | 沒有資料：這部的預告沒有加密。qa 沒有加密預告的樣本 |
| 位元率單位 | **[不確定]**：log 沒有印位元率。見下方 |
| 編碼名稱 | PASS。影片軌被 `h264` 篩選收下 6 個高度。音軌 2 條（日語 [原始]、英語），預設 `lang=ja index=0 native=yes` |

### b2 的預告播放

```
t=19.000 details focus=trailer
t=21.500 play request trailer title=83162991 index=0
[nfsource] video streams: h264 heights [270, 342, 432, 540, 720, 1080], chosen 1080
[nfsource] audio default lang=ja index=0 native=yes
[engine] trailer: no encryption signal in the manifest and the init segments: video through libav, no license
[engine] trailer: video 35 fragments, audio 2 tracks (日語 [原始],英語), duration 65.274s
[trailer] clear
t=22.889 playing id=trailer title=83162991 start_ms=1388 attempt=1
[video] path=libav scheme=clear segment=1 1920x1080
frames: shown=443 dropped=0 (0.00%) span=18.95s avg_fps=23.32
t=42.006 play end id=trailer via=Esc no license report_ms=0 release_ms=5
t=42.006 trailer end reason=back
t=42.006 page=details back from trailer id=83162991 focus=trailer
```

- `Tab` 的焦點順序是「更多」、預告、播放（`details focus=more`、`trailer`、`play`）。DEF-TRAILER-NOID 時是預告、播放、預告。右欄加了「更多」鍵（DEF-DETAIL-RIGHTCOL-NF）。
- 每頁的請求：`[catalog] detailmodal keys` 1 行、`[catalog] similars` 1 行、`[catalog] titlegroup` 1 行。回詳細頁後沒有再送。

### 位元率單位

- `nfsource` 把 `bitrate` 當 kbps（`src/nfsource.rs` 的 `bitrate_kbps`）。log 沒有印位元率的值，qa 不能確認 v4 的單位。
- 選串流的規則是 `h264`、`res_h` 不超過上限，再取最高的 `(res_h, bitrate)`。單位只要所有串流相同，選出的串流就相同。單位會影響的是用位元率計算的地方，qa 沒有查。
- 要確認單位時，要另加診斷行（值），交 lead 決定。

## 其他

- n2 播的是 81697769 的集 81697780，從 0 秒開始。omniplay 送了進度：`[events] start position=0 ok`、`engage position=57 ok`、`stop position=57 ok`。帳號中這一集的書籤變成約 57 秒。播放前的書籤 qa 沒有記錄，沒有還原。
- b1（23:25）：腳本照 DEF-TRAILER-NOID 的 `Tab` 3 次。第 3 次 `Tab` 後焦點在播放鍵，保護在 `Enter` 前停止腳本。沒有送播放請求，`license request` 0 行。改成 `Tab` 2 次後重做 b2。
- #429 的「播完回詳細頁右欄仍在」用 b2 確認，寫在 `docs/qa/DEF-DETAIL-RIGHTCOL-NF.md`。

## v0.7.0-rc.1 確認

- **判定：** PASS
- **日期：** 2026-12-22 20:57（r3）
- **版本：** v0.7.0-rc.1（`db917099`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `31af36fd17610953`）
- **租約：** `RC-v0.7.0`（lead 發，到 21:39）。qa 在 21:05 歸還。
- **執行方式：** `tools/nflease.py run -- tools/headless.sh omniplay-rc browse`（主 tree 的工具）。設 `OMNIPLAY_NO_AUDIO=1` 與 `NFVIEW_UI_LAYOUT=1`。視窗 1280x720。
- **開詳細頁：** 搜尋片名，按 `Enter` 2 次。背景的檢查程式在每次 `Enter` 前讀 log 的頁面與焦點，不符就結束 omniplay。這次沒有結束。
- **log：** 寫檔前過濾 `eyJ`、`Bearer` 與 URL 參數。只在 qa scratchpad，不進 repo。
- **片：** 81697769（影集，預告 2 個）。開詳細頁，按 `Tab` 2 次到預告，按 `Enter` 播第 1 個預告，約 20 秒後按 `Esc`。

| 項目 | 結果 |
|---|---|
| 預告區塊 | `detail trailer=yes`，`items=3 at=0` |
| 預告 id | `[catalog] trailers n=2 keys=__typename,videoId`，`trailers videos n=2 playable=2` |
| 不加密 | `trailer: no encryption signal in the manifest and the init segments: video through libav, no license`、`[trailer] clear`、`[video] path=libav scheme=clear segment=1 1920x1080` |
| 影片 | `video streams: h264 heights [270, 342, 432, 540, 720, 1080], chosen 1080` |
| 播放 | `playing id=trailer title=81697769 start_ms=1289 attempt=1`。`frames: shown=445 dropped=0 (0.00%) span=19.02s` |
| 結束 | `play end id=trailer via=Esc no license report_ms=0 release_ms=4`、`back from trailer id=81697769 focus=trailer` |
| license | 0 次。E123 0 行 |

- pm 的計畫寫「同一個詳細頁播預告」。r1 的 83162991 有預告區塊（`detail trailer=yes`），但 `[catalog] trailers n=0`。qa 改在有 2 個預告的 81697769（r3）播。
- 位元率的單位沒有確認（`handoff/RC-v0.7.0-pm.md` 第 4 節，不擋 promote）。
