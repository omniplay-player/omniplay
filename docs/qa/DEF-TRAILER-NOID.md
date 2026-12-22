# qa 報告：DEF-TRAILER-NOID 與 DEF-SIMILAR-IDS（issue #387）

- **合併 commit：** `ae538486`（PR #421）。執行檔用 `git archive` 取出後 build，31768280 bytes，和 platform 的報告相同。
- **日期：** 2026-12-21
- **項目：** `noid-merged-pm-qa.md` 的 qa 段 1～3、UX-TRAILER-BTN 驗收 (8) Netflix、review N1、UX-DETAIL-SIMILAR 的卡片數。第 4 項（決定 141 的觀察）見 `docs/qa/NF-OBS-TL141.md`。
- **租約：** `DEF-TRAILER-NOID`（lead 發，16:57～17:42）。17:05 歸還。
- **指令：** `tools/nflease.py run -- tools/headless.sh <執行檔> browse`。設定目錄由 omniplay 自己讀，qa 沒有讀。不截圖。不播主片（lead）。
- **腳本的保護：** 每個 `Enter` 前看 log 的頁面狀態，不符就停止。開到別的片、或播預告前出現播放與 license 的行時也停止。預告的 `Enter` 只在 log 最後的焦點是 `details focus=trailer` 時才送。2 次都沒有觸發停止。
- **使用者的程序：** 2 次開始前都看了使用者 browse 的 log，在首頁，沒有播放。

| 次 | 時間 | 片 | 操作 |
|---|---|---|---|
| r1 | 16:58 | 81697769（影集） | 搜尋片名，開詳細頁，滾輪往下 15 格，關閉 |
| r2 | 17:04 | 83162991（電影） | 搜尋片名，開詳細頁，`Tab` 移到預告項目，`Enter` 播預告。第 42 秒 `Esc`，關閉 |

## 結果

| 項目 | 結果 |
|---|---|
| 1. 預告區塊出現（DEF-TRAILER-NOID） | PASS |
| 1. 播 1 次預告（`[trailer] clear`），播完回詳細頁 | **FAIL**：manifest 沒有影片軌，預告沒有開始 |
| 2. 類似影片 25 張，電影卡片有長度（DEF-SIMILAR-IDS） | PASS |
| 3. 每頁請求次數 | PASS |
| UX-TRAILER-BTN (8) Netflix | **FAIL**（同第 1 項的播放） |
| review N1（加密預告） | 沒有資料：預告在判斷加密前就失敗 |
| UX-TRAILER-BTN (8)「接著播 1 集正片沒有 E123」 | 沒有做（lead：不播主片） |

## 第 1 項：預告區塊

| 次 | `[catalog] detailmodal … promo=` | `detail trailer=` | `layout trailer` |
|---|---|---|---|
| r1 | `yes` | `yes` | `section=yes item=172,182,242,165`（捲動後） |
| r2 | `yes` | `yes` | `section=yes item=172,477,242,165` |

- `detailmodal keys=` 有 `promoVideo` 與 `supplementalVideosList`（r1）。
- 開詳細頁時先是 `section=no`，`DetailModal` 的回應到了以後變成 `section=yes`。

## 第 1 項：播預告（r2）

```
t=18.001 details focus=trailer
t=19.000 details focus=play
t=20.001 details focus=trailer
t=21.500 script key=enter
[ui] t=21.500 trailer start
t=21.500 play request trailer title=83162991
[ui] loading show kind=play t=21.500
t=21.500 play prepare id=trailer
site ok; MSL handshake...
handshake ok
[cdm] session opened (message type 0, 2056 bytes)
[trailer] open failed: manifest video: manifest: video_tracks missing
[ui] loading hide reason=error t=23.054
[ui] t=23.054 trailer end reason=error
t=23.054 play error id=trailer (無法開始播放預告。請檢查網路後重新播放。)
```

- 預告的 manifest 回應沒有 `video_tracks`，1.55 秒後顯示錯誤。`[trailer] clear` 與 `[trailer] encrypted` 都沒有出現。
- 錯誤後留在同一部片的詳細頁：`[ui] layout notice` 是「無法播放：無法開始播放預告。請檢查網路後重新播放。」。第 42 秒的 `Esc` 是 `page=search back`，從詳細頁回到搜尋頁。
- 錯誤後沒有新的 `layout trailer` 行，所以預告區塊是否仍在，log 不能確認。
- `license request` 0 行，`license released` 0 行。`E123`、`Quota`、`LEASE WARN`、`panic` 0 行。
- 送的 manifest 請求是 `/playapi/cadmium/manifest/1`（`src/msl.rs` 的 `EP_TRAILER_MANIFEST`）。log 沒有印請求的路徑與次數。**[推論]** 1 次。
- **[不確定]** 失敗的原因：回應的格式和 omniplay 的解析不同，或服務沒有給這個預告的影片軌。qa 沒有記回應的內容。網頁版在 2026-12-19 播過這部片的預告（`docs/qa/NF-OBS-1219.md` 第 31 項）。
- `Tab` 的焦點順序是預告、播放、預告。

## 第 2 項：類似影片

| 次 | `[catalog] similars n=` | `similars ready count=` | `similar=` | 網頁版 |
|---|---|---|---|---|
| r1 | 25 | 25 | `25:3x9 card=301x308`，右上角 `len` 3 張、`kind` 22 張 | 25 |
| r2 | 25 | 25 | `25:3x9 card=301x308`，右上角 `len` 12 張、`kind` 13 張 | 25 |

- 修正前（`e245a683`）2 部都是 1 張（`docs/qa/UX-DETAIL-SIMILAR.md`）。
- 電影卡片的右上角是 `len`，沒有 `-`。長度的鍵 `displayRuntimeSec` 已讀到。

## 第 3 項：每頁請求次數

| 次 | `detailmodal keys` | `similars request` | `license request` |
|---|---|---|---|
| r1 | 1 | 1 | 0 |
| r2 | 1 | 1 | 0 |

- r2 的預告沒有取 license。

## 其他

- 9336 的觀察（決定 141 與補充）在同一個租約做，見 `docs/qa/NF-OBS-TL141.md`。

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
