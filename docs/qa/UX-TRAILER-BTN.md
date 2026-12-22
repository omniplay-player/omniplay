# qa 報告：UX-TRAILER-BTN

- **Issue：** #387（PR #388）
- **合併 commit：** `a2958f67`（0.7.0）。執行檔：用 `git archive` 取出後 build，31594776 bytes，和 platform 的報告相同。
- **日期：** 2026-12-21
- **方式：** issue #387 的驗收 1（REQ-UX-072 (1)～(7)）。`browse --fake` 5 次。
- **執行環境：** 每次用新的暫時 `HOME` 與 5 個 `XDG_*`。開視窗的指令加主 tree 的 `tools/headless.sh`，視窗 1280x720。設 `OMNIPLAY_NO_AUDIO=1` 與 `NFVIEW_UI_LAYOUT=1`。假資料取自 `a2958f67` 的 `tests/fixtures/browse`。預告是公開測試內容（不加密 Angel One，有加密 Sintel）。沒有送服務的請求。
- **腳本：** 選設定檔，搜尋測試片的完整片名，開詳細頁（t=8）。
- **截圖：** 只在 qa scratchpad，判讀後刪除。

## 結果：(1)～(7) PASS（假資料），(8) Netflix FAIL，Disney+ 未驗證

| 次 | 測試片與操作 | log（摘要） | 結果 |
|---|---|---|---|
| t1 | 89401（不加密），`Tab` 2 次，`Enter`，播到結尾 | `detail trailer=yes`，`item=172,476,242,165`。`details focus=trailer`。`trailer start`，`[engine] trailer: no encryption signal ...: video through libav, no license`，`[trailer] clear`，`[video] path=libav scheme=clear`。`trailer ended pos=59.960`，t=74.334 `play end id=trailer via=ended no license`，`trailer end reason=eof`，`page=details back from trailer id=89401 focus=trailer` | PASS。回到詳細頁的截圖：預告項目有焦點框 |
| t2 | 89402（有加密），`Tab` 2 次，`Enter`，第 30 秒 `Esc` | `[trailer] encrypted`，`license request id=trailer`，`[video] path=cdm scheme=cenc`。t=30.007 `play end id=trailer via=Esc license released`，`trailer end reason=back`，`focus=trailer` | PASS。`license released` 在 `trailer end` 之前 |
| t3 | 89403（沒有預告），`Tab` 3 次 | `detail trailer=no`，`section=no item=-`。焦點 `mylist`、`play`、`mylist` | PASS。沒有區塊，`Tab` 只在播放鍵與加入清單之間 |
| t4 | 89401，點預告項目 `tap=293,558`，第 20 秒 `Esc` | `trailer start`，`[trailer] clear`，`path=libav`。`play end ... via=Esc no license`，`trailer end reason=back`，`focus=trailer` | PASS。和 t1 的 `Enter` 相同 |
| t5 | 89404（影集，有預告），開詳細頁 | `section=yes item=172,610,242,165` | 截圖：預告區塊在集數清單下面。項目的下緣是 775，超出 720 的視窗（已知問題，見「其他」） |

| 驗收條件 | 判定 | 證據 |
|---|---|---|
| (1) 有預告時有區塊，沒有時沒有 | PASS | t1 `trailer=yes`，t3 `trailer=no`。截圖：「預告及更多資訊」下 1 個「預告片」項目。上方按鈕列只有播放鍵與加入清單 |
| (2) 請求的種類與次數不變 | PASS | 引用 platform 的單元測試（Falcor 欄位清單的測試 ok）。假資料沒有請求 log 可以比對 |
| (3) 不加密的預告 | PASS | t1：libav，沒有 license，`reason=eof`，回到詳細頁，焦點在預告項目 |
| (3b) 有加密的預告 | PASS | t2：`encrypted`，license 取得，CDM 路徑，`license released` |
| (4) 播放中 `Esc` | PASS | t2、t4：`reason=back`，回到詳細頁，焦點在預告項目 |
| (5) `Enter` 和點選相同 | PASS | t1 與 t4 的 log 順序相同 |
| (6) 不送進度回報 | PASS | t1、t2、t4 的 `[events]` 都是 0 行 |
| (7) 沒有下一集與選集 | PASS | t1 播放中的截圖只有影片。log 沒有 `next:` 行 |
| (8) Netflix | FAIL | 網頁版有預告的 83162991，omniplay 是 `detail trailer=no`。見下面「Netflix 帳號實測」 |
| (8) Disney+ | 未驗證 | lead 決定不另發 Disney+ 租約。Disney+ 沒有預告 id，假資料已驗 `trailer=no` |
| 單元測試、test、clippy、regress、Actions | PASS | 引用 platform 的報告（passed 978，`summary pass=16 diff=0`） |
| log | PASS | 5 次結束碼都是 0，`panic` 0 行，`unknown action` 0 行。預告 id 沒有出現在 log |

## 其他

- 已知問題（PR 已寫明，lead 決定交下一個詳細頁任務）：視窗 1280x720 時，影集的預告項目超出視窗下緣 55 px（t5：`item=172,610,242,165`）。
- t2 的測試內容是 `no-auth proxy`，log 有 `license end (no-auth proxy: no release request)`。服務的 release 要在 Netflix 實測時確認。

## Netflix 帳號實測（2026-12-21 11:55～12:12，租約 UX-TRAILER-BTN）

- **執行檔：** `a2958f67`（同上）。用 `tools/nflease.py run` 開 `browse` 3 次，`catalog details` 1 次，每次之間等 300 秒。不截圖，不用 9336。
- **安全措施：** 腳本在詳細頁出現 `detail trailer=no`、或開到別的片時，對 qa 自己的 omniplay 程序送 SIGTERM，不送後面的 `Enter`。所以 3 次都沒有播放。
- **使用者的程序：** 每次開始前看使用者 browse 的 log，在 Netflix 首頁，沒有播放。

| 次 | 時間 | 開詳細頁的方法 | log | 結果 |
|---|---|---|---|---|
| n1 | 11:55:28 | 首頁第 0 排第 1 張的資訊區 | `page=details open id=81167119 kind=show`，`layout trailer ... section=no item=-`，`detail trailer=no` | 沒有預告區塊 |
| n2 | 12:00:55 | 主打區「更多資訊」 | `page=details open id=83143797 kind=movie`，`detail trailer=no` | 沒有預告區塊 |
| — | 12:06 | `catalog details 83162991`（查片名，用來搜尋） | 結束碼 0。片名只留在 qa scratchpad | — |
| n3 | 12:11:40 | 搜尋 83162991 的片名，開詳細頁 | `page=details open id=83162991 kind=movie`，`layout trailer id=83162991 section=no item=-`，`detail trailer=no` | 沒有預告區塊 |

- 3 次的 `license`、`play request` 都是 0 行。`E123`、`Quota`、`LEASE WARN`、`panic` 0 行。租約 12:12 歸還。
- 83162991 在 2026-12-19 的網頁版有預告（`docs/qa/NF-OBS-1219.md` 第 31 項：詳細頁自動播預告，`params.viewableId` 和 `DetailModal` 的 `promoVideo.id` 相同）。
- **判定 FAIL 的理由：** 網頁版有預告的片，omniplay 不顯示區塊。所以沒有播到預告，platform 列的 3 件事（`promoVideo` 的形狀、v4 回應的欄位名稱、`drmVersion`）也沒有資料。
- **[不確定]** 這部片在 2026-12-21 的網頁版是否仍有預告。這次的租約沒有用 9336。

### `promoVideo` 的鍵（2026-12-21 12:17～12:23，租約 UX-DETAIL-FILL-NF）

lead 要判斷「沒有預告」還是「解析問題」，所以 qa 在 UX-DETAIL-FILL-NF 的租約中加了 1 行診斷。

- **執行檔：** `a0eef046` 加 1 行 qa 的本機診斷，沒有 commit。`trailer_id` 解析前，印 `[qa-diag] details promoVideo raw=<形狀> resolved=<形狀>`。
  - `raw` 是 Falcor video 節點上的 `promoVideo` 值。`resolved` 是經 `field()` 解開 `$atom` 與參照後的值。
  - 形狀只印型別與鍵名（absent、null、number、string、`array[n]`、`object{鍵:型別}`、`$type`），不印值。
- **不播放：** 2 次都只開詳細頁再離開。`license`、`play request` 0 行。

| 次 | 片 | 診斷行 | `detail trailer` |
|---|---|---|---|
| r1 12:17:20 | 81167119（show） | `raw=absent resolved=absent` | no |
| r2 12:23:03 | 83162991（movie，網頁版 12-19 有預告） | `raw=absent resolved=absent` | no |

- **結果：** Falcor 詳細頁回應的 video 節點沒有 `promoVideo` 這個鍵。`null`、`$atom`、參照都不是，是整個鍵不存在。
- 同一個請求的其他欄位有回來。例如 `maturity`、`delivery`、`numSeasonsLabel`（見 `docs/qa/UX-DETAIL-FILL-NF.md`）。所以請求本身有效，只是服務沒有回 `promoVideo`。
- **判定：** 不是 `promo_video_id` 的解析問題。在現在的請求方式下，Falcor 不給 `promoVideo`。網頁版的 `promoVideo.id` 來自 GraphQL `DetailModal`（`docs/qa/NF-OBS-1219.md` 第 31 項）。
- **[推論]** 只請求 `promoVideo` 這一層時，Falcor 不回這個欄位。用更深的路徑（例如 `promoVideo` 下的 `id`）是否會回，qa 沒有試，未確認。

## 原始資料

- qa scratchpad 的 `tr/run.sh` 與各次的 log（本機，沒有 commit）。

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
