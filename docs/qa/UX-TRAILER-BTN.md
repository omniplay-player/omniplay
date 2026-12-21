# qa 報告：UX-TRAILER-BTN

- **Issue：** #387（PR #388）
- **合併 commit：** `a2958f67`（0.7.0）。執行檔：用 `git archive` 取出後 build，31594776 bytes，和 platform 的報告相同。
- **日期：** 2026-12-21
- **方式：** issue #387 的驗收 1（REQ-UX-072 (1)～(7)）。`browse --fake` 5 次。
- **執行環境：** 每次用新的暫時 `HOME` 與 5 個 `XDG_*`。開視窗的指令加主 tree 的 `tools/headless.sh`，視窗 1280x720。設 `OMNIPLAY_NO_AUDIO=1` 與 `NFVIEW_UI_LAYOUT=1`。假資料取自 `a2958f67` 的 `tests/fixtures/browse`。預告是公開測試內容（不加密 Angel One，有加密 Sintel）。沒有送服務的請求。
- **腳本：** 選設定檔，搜尋測試片的完整片名，開詳細頁（t=8）。
- **截圖：** 只在 qa scratchpad，判讀後刪除。

## 結果：PASS（(8) Netflix 與 Disney+ 待帳號實測）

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
| (8) Netflix 與 Disney+ | 待驗證 | 要帳號。qa 另向 lead 申請租約 |
| 單元測試、test、clippy、regress、Actions | PASS | 引用 platform 的報告（passed 978，`summary pass=16 diff=0`） |
| log | PASS | 5 次結束碼都是 0，`panic` 0 行，`unknown action` 0 行。預告 id 沒有出現在 log |

## 其他

- 已知問題（PR 已寫明，lead 決定交下一個詳細頁任務）：視窗 1280x720 時，影集的預告項目超出視窗下緣 55 px（t5：`item=172,610,242,165`）。
- t2 的測試內容是 `no-auth proxy`，log 有 `license end (no-auth proxy: no release request)`。服務的 release 要在 Netflix 實測時確認。

## 原始資料

- qa scratchpad 的 `tr/run.sh` 與各次的 log（本機，沒有 commit）。
