# qa 報告：UX-DETAIL-COLLECTION

- **Issue：** #419（PR #420）。本 PR 是第 1 段（lead 決定 139 補充）。
- **合併 commit：** `74de655f`（0.7.0）。執行檔用 `git archive` 取出後 build，31756552 bytes，和 platform 的報告相同。
- **日期：** 2026-12-21
- **方式：** REQ-UX-080 (1)～(4)、REQ-UX-081 (1)～(4)。`browse --fake` 7 次。
- **執行環境：** 每次用新的暫時 `HOME` 與 4 個 `XDG_*`。開視窗的指令加主 tree 的 `tools/headless.sh`。設 `OMNIPLAY_NO_AUDIO=1` 與 `NFVIEW_UI_LAYOUT=1`。假資料取自 `74de655f` 的 `tests/fixtures/browse`。只用假資料，沒有送服務的請求。直接播放用假目錄的公開測試內容。
- **開詳細頁：** 選設定檔，搜尋完整片名，按 `Enter`（`2:key=enter;4:key=slash;5:text=<片名>;7:key=enter;8:key=enter`）。
- **截圖：** 只在 qa scratchpad，判讀後刪除。
- **7 次的結束碼都是 0。** `panic`、`unknown action` 與 `script: bad` 都是 0 行。

| 次 | 片 | 視窗 | 操作 |
|---|---|---|---|
| a | 89801（電影，13 位演員，系列 7 部） | 1280x720 | 截圖。點「更多」（1000,336），截圖。滾輪往上 12 格，截圖 |
| x | 89801 | 1888x951 | 截圖。滾輪往下 3 格，截圖 |
| t | 89802（電影，3 位演員，沒有系列） | 1280x720 | 截圖。捲到底，截圖 |
| s | 89803（影集，5 位演員，有系列資料） | 1280x720 | 截圖。捲到底，截圖 |
| k | 89801 | 1280x720 | `Tab` 2 次，截圖。`Enter`，截圖 |
| p | 89801 | 1280x720 | 點選集第 2 張卡片的圖片（640,600）。播放中按 `Esc` |
| i | 89801 | 1888x951 | 點選集第 1 張卡片的資訊區（626,760）。播放中按 `Esc` |

## 結果：PASS（第 1 段的範圍）

- REQ-UX-081 (5)（注入錯誤）、(6)（Netflix 的請求）在後續任務 UX-DETAIL-COLLECTION-NF，本報告沒有測。

## REQ-UX-080：「更多」與「關於」

| 條件 | log 或截圖 | 結果 |
|---|---|---|
| (1) 13 位演員 | a 截圖：右欄是「演員：林測試, 陳範例, 王假名, 更多」，「更多」是斜體。`more=985,328,30,17` | PASS |
| (2) 點「更多」 | `t=10.541 details more id=89801 top=10`。`[ui] scroll details` 在 200.27 ms 到目標，只有 1 段。版面 `page off=1258 max=1258`，`about=172,624,936,64:cast=13`。點了之後沒有新的 `[fake]` 請求 | PASS |
| (2) 截圖 | 「類似影片」下面是「關於《選集測試電影》」。13 位演員和假資料的順序相同（林測試 … 謝末位）。區塊在 y 624～688，在可見範圍內 | PASS |
| (3) 3 位演員 | t：`more=-`，`about=172,467,936,64:cast=3`。截圖：右欄沒有「更多」，「關於《選集測試三人》」有 3 位 | PASS |
| (4) 鍵盤 | k：`details focus=mylist`、`details focus=more`。截圖：「更多」有焦點框。`Enter` 後 `details more id=89801 top=10`，版面和 (2) 相同（`off=1258`，`about=…624…`） | PASS |

- 「關於」停在頁面底（y 624），不在可見範圍的頂端。頁面已經捲到底（`off=max`）。照 lead 在 issue #419 的解讀（捲到頂端，夾限在頁面底），不判定問題。
- 影集 89803（5 位演員）也有「更多」，「關於」有 5 位（s 截圖）。

## REQ-UX-081：選集區塊

| 條件 | log 或截圖 | 結果 |
|---|---|---|
| (1) 7 部同系列 | `collection=7:3x3 card=301x308 top=436 corners=kind,len,len,kind,len,kind,len`。截圖：標題「《選集測試系列》選集」，左邊有圖示。7 張排成 3、3、1 | PASS |
| (2) 區塊順序 | a 開啟時的 y：選集 436，類似影片 1466，關於 1882。a 的第 2 張截圖：類似影片下面是關於 | PASS |
| (3) 影集有系列資料 | s：`collection=-`。截圖：集清單下面直接是「關於」，沒有選集標題 | PASS |
| (3) 沒有系列的電影 | t：`collection=- similar=-`，`page max=0`。截圖：簡介下面直接是「關於」，沒有空的標題 | PASS |
| (4) 點卡片的圖片 | p：`[ui] loading show kind=play t=10.075`，`page=details collection play index=1 id=89812`，`play direct load id=89812 kind=movie`，`play request id=89812 title=89812 direct=true`，`playing id=89812`。沒有 `page=details open id=89812` | PASS |
| (4) `Esc` | p：`play end id=89812 via=Esc license released`，`page=details back from play id=89812`，`page=details resume id=89801`。版面回到 `off=0`，`collection=7:3x3`，`similar=3:3x1` | PASS |
| (4) 點卡片的資訊區 | i：`collection play index=0 id=89811`，`play direct load id=89811 kind=show`，`play request id=89811101`。`Esc` 後 `resume id=89801` | PASS（和點圖片相同） |

卡片的內容（a、x 的截圖）和假資料相同：

| 序 | id | 右上角 | 分級 | 高畫質 | 年份 |
|---|---|---|---|---|---|
| 0 | 89811 | 共 26 集 | 13+ | 有 | 1995 |
| 1 | 89812 | 1 小時 27 分鐘（5220 秒） | 16+ | 有 | 1997 |
| 2 | 89813 | 1 小時 9 分鐘（4140 秒） | 16+ | 沒有 | 1998 |
| 3 | 89814 | 2 季 | 13+ | 沒有 | 2009 |
| 4 | 89815 | 1 小時 48 分鐘（6480 秒） | 13+ | 有 | 2009 |
| 5 | 89816 | 共 12 集 | 7+ | 沒有 | 2012 |
| 6 | 89817 | 2 小時 35 分鐘（9300 秒） | 13+ | 沒有 | 2021 |

- 每張卡片有簡介，最多 4 行，結尾是「…」。

## 其他

- 驗收 2、3（Netflix 的請求、單元測試、build、test、clippy、regress、PR check）由 review 與 platform 驗證，見 `docs/test-reports/UX-DETAIL-COLLECTION.md`（合計 1012 passed，failed 0）。
- 觀察，不在本任務的驗收：
  - x（1888x951）往下捲 3 格後，「關閉 Esc」按鈕蓋住選集第 3 張卡片右上角的文字（「1 小時 9 分鐘」只看到「1 小」）。和 UX-DETAIL-SIMILAR 報告記的是同一件事。
  - p 播放中第 4 秒的截圖全黑。log 在截圖前 0.9 秒有 `first frame`，`frames: shown=54 dropped=4`。**[推論]** 公開測試內容開頭的畫面是黑的，沒有確認。

## v0.7.0-rc.1 重測

- **版本：** v0.7.0-rc.1（`db917099`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `31af36fd17610953`）
- **判定：** PASS（第 1 段，假資料）
- **日期：** 2026-12-22 19:05
- **執行環境：** 和上方相同。假資料取自 `db917099` 的 `tests/fixtures/browse`。4 次（a、t、s、k）的結束碼都是 0，`panic`、`unknown action`、`script: bad` 都是 0 行。
- **腳本：** 和上方的 a、t、s、k 相同。沒有重跑 x、p、i。

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| REQ-UX-080 (1) 13 位演員 | PASS | a：`more=985,328,30,17`。截圖：右欄是「演員：林測試, 陳範例, 王假名, 更多」，「更多」是斜體 |
| REQ-UX-080 (2) 點「更多」 | PASS | a：`t=10.540 details more id=89801 top=10`。`[ui] scroll details` 在 200.00 ms 到目標，只有 1 段。版面 `page off=1258 max=1258`，`about=172,624,936,64:cast=13`。點了之後沒有新的 `[fake]` 請求。截圖：「類似影片」下面是「關於《選集測試電影》」，13 位演員和假資料的順序相同 |
| REQ-UX-080 (3) 3 位演員 | PASS | t：`more=-`，`about=172,467,936,64:cast=3`。截圖：右欄沒有「更多」，「關於《選集測試三人》」有 3 位 |
| REQ-UX-080 (4) 鍵盤 | PASS | k：`details focus=mylist`、`details focus=more`。截圖：「更多」有焦點框。`t=13.000 details more id=89801 top=10`，之後 `page off=1258 max=1258`，`about=172,624,936,64:cast=13` |
| REQ-UX-081 (1) 7 部同系列 | PASS | a：`collection=7:3x3 card=301x308 top=436 corners=kind,len,len,kind,len,kind,len`。截圖：7 張排成 3、3、1，第 1 列右上角是「共 26 集」「1 小時 27 分鐘」「1 小時 9 分鐘」 |
| REQ-UX-081 (2) 區塊順序 | PASS | a 開啟時的 y：選集 436，類似影片 1466（`similar=3:3x1 card=301x308 top=1466`），關於 1882 |
| REQ-UX-081 (3) 影集有系列資料 | PASS | s：`collection=-`。截圖：集清單下面直接是「關於《選集測試影集》」，有 5 位演員 |
| REQ-UX-081 (3) 沒有系列的電影 | PASS | t：`collection=- similar=-`，`page off=0 max=0`。截圖：簡介下面直接是「關於」 |
| 單元測試 | PASS | 引用 `docs/releases/v0.7.0-rc.1.log`：`collection_cards`、`collection_one_request`、`collection_failure_no_section`、`collection_kept_after_play`、`collection_card_plays_and_back`、`more_scrolls_to_about`、`tab_to_more_and_enter`、`cast_three_and_more`、`info_and_right_lines` 都是 ok。lib `1024 passed; 0 failed; 4 ignored`，其他 24 passed |

- 4 次的版面數字和 main（`74de655f`）相同。差別只有點「更多」後的捲動時間：main 是 200.27 ms，rc 是 200.00 ms。
- 和上方不同：選集標題是「選集測試系列」，沒有「《》選集」。這是 UX-DETAIL-COLLECTION-NF（#422）改的，不判定問題。
- REQ-UX-081 (4)（點卡片播放、`Esc` 返回）沒有重跑，引用 main 的結果（本報告上方）與單元測試 `collection_card_plays_and_back`、`collection_kept_after_play`。
