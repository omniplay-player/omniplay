# qa 報告：UX-NOTIFY

- **Issue：** #555（PR #557）
- **合併 commit：** `0acdaed4`（0.19.0）。測試報告 `docs/test-reports/UX-NOTIFY.md`。
- **執行檔：** main `2ba5b655`（包含 `0acdaed4`），用 `git archive` 取出後 build（33064616 bytes）。
- **日期：** 2026-12-24
- **判定：** PASS。假資料 PASS。Netflix 實測 PASS（滑鼠操作）。按鍵操作只用假資料驗過，見「Netflix 實測」。

## 方式

- 指令：主 tree 的 `tools/headless.sh` 加 `browse --fake <2ba5b655 的 tests/fixtures/browse>`。每次執行都設暫時的 `HOME` 與 XDG 變數，加 `NFVIEW_UI_LAYOUT=1`、`OMNIPLAY_NO_AUDIO=1`。
- 通知檔用 `NFVIEW_FAKE_NOTIFICATIONS` 指定：
  - 預設 `notifications.json`：3 則未讀。第 1、2 則有 `titleId`（81000、81001），第 3 則沒有。
  - `notifications-9.json`：9 則。
  - `notifications-read.json`：3 則都已讀。
  - `none.json`：檔案不存在，等於沒有通知資料。
- 鈴的位置取自 `layout notify` 行：`bell=1010,18,44,44`。清單取自 `panel=654,68,400,264`，每則高 88。
- 截圖只存在 qa 的暫存目錄，沒有進 repo。

## 結果（REQ-UX-061）

| 驗收項目 | 結果 | 判定 |
|---|---|---|
| (1) 點，沒有數字 | `layout notify bell=1010,18,44,44 dot=true count=3`，`notify count=3 unread=3`。截圖：鈴的右上角有 1 個白點，沒有數字 | PASS |
| (2) 滑鼠停在鈴上 | 3.500 秒移到鈴上，3.656 秒 `notify open via=hover count=3`（0.156 秒）。截圖的 3 則和假資料相同：圖、標題、內文，各最多 2 行，超過用「…」，右側有未讀的點 | PASS |
| (2) 移開後點鈴 | 移開後 `notify close via=leave`。點鈴：`nav=notify via=click`，`notify open via=click count=3`，內容相同 | PASS |
| (3) 開啟清單不送請求 | 2 次開啟到關閉或點選之間，log 沒有 `request` 的行 | PASS |
| (4) 9 則可以捲到最後 | `panel=654,68,400,528 rows=9`。在清單上用滾輪捲 3 次。截圖：看得到第 4～9 則，最後 1 則完整顯示 | PASS |
| (5) 只用按鍵 | 從首頁按 `↑` 2 次到頂端列，`→` 6 次到 `focus bar=notify`。`Enter`：`notify open via=enter`。`↓`：`notify focus index=0`，截圖第 1 則有白色焦點框。`Esc`：`notify close via=esc` | PASS |
| (5) 按鍵開詳細頁 | 再按 `Enter`、`↓`、`Enter`：`notify click index=0 via=enter open=details`，同一刻 `page=details open id=81000` | PASS |
| (6) 都已讀 | `dot=false count=3`，`unread=0`。截圖：鈴沒有點 | PASS |
| (6) 沒有通知資料 | log 沒有 `notify` 的行，`shown=` 沒有 `notify`。截圖：頂端列只有搜尋與設定檔，沒有鈴 | PASS |
| (7) 點沒有 `titleId` 的那則 | `notify click index=2 via=click open=none`。截圖：清單保持開啟，畫面不變。log 沒有請求 | PASS |
| (7) 點有 `titleId` 的那則 | `notify click index=0 via=click open=details`，`notify close via=pick`，`page=details open id=81000`。和假資料第 1 則的 `titleId` 相同 | PASS |
| (7) 沒有「已讀」請求 | 點選前後只有詳細頁自己的請求（`page=details similars request id=81000`），沒有其他請求 | PASS |
| 圖示 | 截圖的鈴是白色線條的中性圖示，頂端列沒有服務的圖示與配色 | PASS |
| log 只印數量 | `notify` 的行只有數量、索引與方式，沒有通知的文字與 id | PASS |

## 其他

- 滑鼠開啟的清單關閉後，滑鼠停在卡片上，卡片照常展開（`card details request id=81016`）。這是卡片自己的請求，不是通知的請求。

## Netflix 實測

- **執行檔：** main `2ba5b655`。
- **租約：** UX-NOTIFY（Netflix），2026-12-24。執行 2 次 `tools/nflease.py run`，09:35 歸還。不播放。log 寫檔前過濾，沒有截圖。

| 項目 | 結果 | 判定 |
|---|---|---|
| 通知資料 | `notify count=8 unread=0`。頂端列有鈴（`shown=…,notify,…`） | PASS |
| 點 | 8 則都已讀：`dot=false` | PASS |
| 滑鼠停在鈴上 | 6.000 秒移到鈴上，6.154 秒 `notify open via=hover count=8`。`panel=654,68,400,528 rows=8` | PASS |
| 點鈴 | `notify open via=click count=8 stay` | PASS |
| 開清單不送請求 | 開啟到點選之間，log 沒有 `request` 的行 | PASS |
| 點第 1 則 | `notify click index=0 via=click open=details`，同一刻 `page=details open id=83138194`。詳細頁讀回後 `kind=show`，0.216 秒 `ready` | PASS |

- 第 1 則的 `titleId` 不在 log 裡（log 只印數量），所以不能直接比對 id。詳細頁正常開啟，有 12 集。
- 第 2 次執行要用按鍵開清單，沒有做成：
  - Disney+ 剛重新登入，記住的設定檔要 PIN。開頭出現 Disney+ 的設定檔選單，按鍵落在選單上。
  - 這次執行把 omniplay 記住的 Disney+ 設定檔切到 #3，已回報 lead。
  - 按鍵操作只有假資料的結果（上面的 (5)）。
- 2 次執行都沒有 manifest、license、`E123` 的行。

## v0.19.0-rc.4 驗收（最終 rc）：假資料

- **版本：** v0.19.0-rc.4
- **執行檔：** `omniplay-rc`，`omniplay 0.1.0 (043bc511)`。
- **判定（假資料）：** PASS。Netflix 實測另外記錄。

### 方式

- 指令：主 tree 的 `tools/headless.sh` 加 `omniplay-rc browse --fake <043bc511 的 tests/fixtures/browse>`。
- 每次執行都設暫時的 `HOME` 與 XDG 變數，加 `NFVIEW_UI_LAYOUT=1`、`OMNIPLAY_NO_AUDIO=1`。
- 通知檔用 `NFVIEW_FAKE_NOTIFICATIONS` 指定（假資料目錄中的檔名）：預設 `notifications.json`（3 則未讀）、`notifications-9.json`、`notifications-read.json`、`none.json`（不存在）。
- 鈴：`bell=1010,18,44,44`。清單：`panel=654,68,400,264`，每則高 88。

### 結果

| 項目 | 結果 | 判定 |
|---|---|---|
| (1) 點，沒有數字 | `layout notify bell=1010,18,44,44 dot=true count=3`，`notify count=3 unread=3`。截圖：鈴的右上角有 1 個白點，沒有數字 | PASS |
| (2) 滑鼠停在鈴上 | 3.500 秒移到鈴上，3.684 秒 `notify open via=hover count=3`（0.184 秒）。截圖的 3 則和假資料相同：圖、標題、內文，各最多 2 行，超過用「…」，右側有未讀的點 | PASS |
| (2) 移開後點鈴 | 移開後 `notify close via=leave`。點鈴：`nav=notify via=click`，`notify open via=click count=3` | PASS |
| (3) 開啟清單不送請求 | 開啟到點選之間，log 沒有 `request` 的行 | PASS |
| (4) 9 則可以捲到最後 | `panel=654,68,400,528 rows=9`。滾輪 15 格後，截圖看得到第 4～9 則，最後 1 則完整顯示 | PASS |
| (5) 只用按鍵 | 從首頁按 `↑` 2 次、`→` 6 次到 `focus bar=notify`。`Enter`：`notify open via=enter`。`↓`：`notify focus index=0`，截圖第 1 則有白色焦點框。`Esc`：`notify close via=esc` | PASS |
| (5) 按鍵開詳細頁 | 再按 `Enter`、`↓`、`Enter`：`notify click index=0 via=enter open=details`，同一刻 `page=details open id=81000` | PASS |
| (6) 都已讀 | `dot=false count=3`，`notify count=3 unread=0` | PASS |
| (6) 沒有通知資料 | log 沒有 `notify` 的行，`shown=` 沒有 `notify` | PASS |
| (7) 點沒有 `titleId` 的那則 | `notify click index=2 via=click open=none`。截圖：清單保持開啟，畫面不變。log 沒有請求 | PASS |
| (7) 點有 `titleId` 的那則 | `notify click index=0 via=click open=details`，`notify close via=pick`，`page=details open id=81000` | PASS |
| (7) 沒有「已讀」請求 | 點選後只有詳細頁自己的請求（`page=details similars request id=81000`） | PASS |
| 圖示 | 截圖的鈴是白色線條的中性圖示，頂端列沒有服務的圖示與配色 | PASS |
| log 只印數量 | log 沒有通知的標題文字與 id（搜尋「測試通知」與 `81001`：0 筆） | PASS |

- (4) 滾輪 3 格時看到第 2～8 則，6 格時第 9 則下緣還在清單外。15 格後到底。main 的驗收是 3 格到底。執行時主機 load 約 85～100，捲動的動畫可能還沒跑完 [不確定]。
- 截圖只存在 qa 的暫存目錄，沒有進 repo。

## v0.19.0-rc.4 驗收（最終 rc）：Netflix 實測

- **版本：** v0.19.0-rc.4
- **執行檔：** `omniplay-rc`，`omniplay 0.1.0 (043bc511)`。
- **租約：** RC0190-RC4-NF（Netflix，lead 核准），2026-12-24 19:48。執行 1 次 `tools/nflease.py run`，不播放。log 寫檔前過濾，沒有截圖。
- **設定檔：** Netflix #2、Disney+ #2 in use，沒有設定檔選單。

| 項目 | 結果 | 判定 |
|---|---|---|
| 通知資料 | `notify count=9 unread=1`。頂端列有鈴（`shown=…,notify,…`），`bell=1010,18,44,44 dot=true count=9` | PASS |
| 滑鼠停在鈴上 | 6.004 秒移到鈴上，6.176 秒 `notify open via=hover count=9`。`panel=654,68,400,528 rows=9` | PASS |
| 點鈴 | `notify open via=click count=9 stay` | PASS |
| 開清單不送請求 | 開啟到點選之間，log 沒有 `request` 的行 | PASS |
| 點第 1 則 | `notify click index=0 via=click open=details`，同一刻 `page=details open id=83030819`，0.201 秒 `ready` | PASS |

- log 沒有 manifest、license、`E123` 的行。
- **判定：** PASS。假資料也 PASS（上一節）。按鍵操作只用假資料驗過，和 main 的驗收相同。
