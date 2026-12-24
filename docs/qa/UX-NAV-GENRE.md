# qa 報告：UX-NAV-GENRE

- **Issue：** #545（PR #547）
- **合併 commit：** `8f05657d`。測試報告 `docs/test-reports/UX-NAV-GENRE.md`。
- **執行檔：** main `09620026`（包含 `8f05657d`），用 `git archive` 取出後 build（32989928 bytes）。
- **日期：** 2026-12-24
- **判定：** v0.19.0-rc.4 PASS（假資料與 Netflix 實測 (8)，見最後 2 節）。main `0ba37fdc` 與 rc.2 的 Netflix 實測 FAIL：節目頁與電影頁沒有「類型」選單。

## 方式

- 指令：主 tree 的 `tools/headless.sh` 加 `browse --fake <09620026 的 tests/fixtures/browse>`。每次執行都設暫時的 `HOME` 與 XDG 變數，加 `NFVIEW_UI_LAYOUT=1`、`OMNIPLAY_NO_AUDIO=1`。
- 操作用 `NFVIEW_UI_SCRIPT`。頂端列的位置取自 `layout bar` 行：節目 `118,18,64,44`，電影 `188,18,64,44`。「類型」鈕取自 `layout genre` 行：`128,406,104,32`。

## 結果

| 驗收項目 | 結果 | 判定 |
|---|---|---|
| (1) 節目 | 點頂端列「節目」：0.034 秒後 `page=shows open`，0.536 秒後 `page=shows ready … rows=3 more=yes genres=3` | PASS |
| (1) 電影 | 點「電影」：0.033 秒後 `page=movies open`，0.534 秒後 `page=movies ready … rows=3 more=yes genres=3` | PASS |
| (3) 主打區與排 | 截圖：頂端有主打區（片名、簡介、「播放」「更多資訊」），下面是「節目」標題、「類型」鈕與多排 | PASS |
| (3) 停留不開 | 滑鼠停在「類型」上 2.3 秒：截圖沒有選單，log 沒有 `open=true` | PASS |
| (3) 點選才開 | 點「類型」：`layout genre … open=true`，3 個項目。截圖有選單（3 個假資料類型） | PASS |
| (3) 選 1 個類型 | 點第 1 項：0.537 秒後 `page=genre open rows=3`。截圖的頁首是這個類型的名稱。按 `Esc` 回到節目頁 | PASS |
| (3) 載入更多排 | 節目頁：`page=shows more ready rows=2 total=5`、`rows=2 total=7`。電影頁相同（3 → 5 → 7 排）。假資料共 7 排，捲到底後沒有再載入 | PASS |
| (6) 點卡片 | 節目頁點第 1 排第 3 張：`page=details open id=81007 kind=show`。電影頁：`page=details open id=81003 kind=movie` | PASS |
| (6) `Enter` | 2 頁都開啟詳細頁（`page=details open`） | PASS |
| (6) `Esc` 留在這一頁 | 關閉詳細頁後再按 `Esc`：`page=shows esc stay`、`page=movies esc stay`，截圖仍是該頁 | PASS |
| 沒有服務名稱與服務列 | 截圖的項目名稱是「節目」「電影」「類型」。頁面上沒有首頁的服務列（設定檔切換、移除服務） | PASS |
| UX-DETAIL-LINKS 的類型頁沒有退步 | 搜尋「連結測試電影」，點右欄第 1 個類型：`page=genre open rows=3`，`more` 到 `total=6`。`Esc` 回到詳細頁（`page=details resume id=90101`），再按 `Esc` 回到搜尋 | PASS |
| (8) Netflix 的節目頁、電影頁 | 2 頁都開得起來，「類型」選單沒有出現：取子類型的請求回 `BAD_REQUEST`。見「Netflix 實測 (8)」 | FAIL |

## 其他

- 從類型頁按 `Esc` 回到節目頁時，log 寫的是 `page=home back top=0`。畫面是節目頁，只有 log 的名稱不對。UX-DETAIL-LINKS 的報告已記錄同樣的情形。
- 截圖只存在 qa 的暫存目錄，沒有進 repo。

## Netflix 實測 (8)

- **執行檔：** main `0ba37fdc`（包含 `afc843d0` 與 DEF-GENRE-CATEGORYID-R2），用 `git archive` 取出後 build（33059192 bytes）。
- **租約：** RC0180-RC3（Netflix），2026-12-24。用這個執行檔執行 2 次 `tools/nflease.py run`，09:22 歸還。不播放。log 寫檔前過濾。
- **操作：** 點頂端列「節目」（`118,18,64,44`），再點「電影」（`188,18,64,44`），用滾輪捲到底。

| 核對項目 | 結果 | 判定 |
|---|---|---|
| 節目頁 | `page=shows ready ms=2574 service=netflix rows=7 more=yes genres=0` | PASS |
| 電影頁 | `page=movies ready ms=2728 service=netflix rows=7 more=yes genres=0` | PASS |
| 電影頁載入更多排 | 每次 8 排：15、23、31、39、47。最後 `genre sections rows=1 more=no`，共 48 排。沒有錯誤 | PASS |
| `genre subgenres n=` | 2 頁都是 `n=0`。前一行是 `pinot errors: n=1 kinds=ValidationError/BAD_REQUEST paths=- vars=options`，`genre subgenres failed (… genre subgenres: graphql error)` | FAIL |
| 「類型」選單 | `genres=0`，沒有「類型」鈕，不能選類型 | FAIL |
| 電影的 genreId 34399 | log 不印 genreId。電影頁的內容是電影（`card details … id=81756797`，詳細頁沒有季），第 1 頁與更多排都沒有錯誤，推測 id 正確 [不確定] | 不能判定 |
| 請求的種類 | log 不印請求名稱。從 log 看得到 3 種：第 1 頁（`genre page`）、子類型（`genre subgenres`）、更多排（`genre sections`）。只有子類型失敗 | 參考 |

- 原因推測：子類型的請求也送了 `options`，伺服器不接受這個變數（`ValidationError`，`vars=options`）。DEF-GENRE-CATEGORYID-R2 為類型頁加上 `options` 後才出現 [不確定]。
- 2 次執行都沒有 manifest、license、`E123` 的行。
- Disney+ 這一側：`error page=shows service=disney retry (catalog: not logged in …)`。omniplay 的 Disney+ 登入已失效，和本任務無關。

## v0.19.0-rc.2 試驗（不是正式驗收）

- **執行檔：** `omniplay-rc`，`omniplay 0.1.0 (c5a09d51)`。內含 UX-NAV-GENRE-R2。
- **租約：** RC0190-RC2（Netflix），2026-12-24。執行 1 次 `tools/nflease.py run`，11:41 歸還。不播放。
- **結果：** FAIL。
  - 節目頁與電影頁都沒有 GraphQL 錯誤，`BAD_REQUEST` 已經沒有了。
  - 2 頁都是 `genre subgenres n=0`、`genres=0`，沒有「類型」選單。
- **原因（網頁觀察，9336，CDP 只讀）：** `GetGenreSubgenres` 的回應（狀態 200）結構如下，只記錄鍵、型別與格式：

| 路徑 | 型別或格式 |
|---|---|
| `data.navigationMenuCategories[]` | 陣列，1 個元素（`__typename` 是 `NavigationMenuCategory`） |
| `…[].id` | 字串，格式 `<英文>-<數字>` |
| `…[].title`、`…[].unifiedEntityId` | 字串；`unifiedEntityId` 的格式是 `<英文>:<數字>` |
| `…[].subGenres[]` | 陣列，節目頁 24 個 |
| `…[].subGenres[].id` | 字串，格式 `<英文>-<數字>` |
| `…[].subGenres[].title` | 字串 |
| `…[].subGenres[].unifiedEntityId` | 字串，格式 `<英文>:<數字>` |

- rc.2 的 `parse_subgenres` 只找有 `genreId` 鍵的物件。回應裡沒有 `genreId`，數字在 `id` 的字首後面（推測是 `genre-<數字>`）[不確定]，所以 1 個也沒有解析到。

## v0.19.0-rc.4 驗收（最終 rc）：假資料

- **版本：** v0.19.0-rc.4
- **執行檔：** `omniplay-rc`，`omniplay 0.1.0 (043bc511)`。內含 UX-NAV-GENRE-R2 與 R3。
- **判定（假資料）：** PASS。Netflix 實測 (8) 另外記錄。

### 方式

- 指令：主 tree 的 `tools/headless.sh` 加 `omniplay-rc browse --fake <043bc511 的 tests/fixtures/browse>`。
- 每次執行都設暫時的 `HOME` 與 XDG 變數，加 `NFVIEW_UI_LAYOUT=1`、`OMNIPLAY_NO_AUDIO=1`。
- 操作用 `NFVIEW_UI_SCRIPT`。頂端列：節目 `118,18,64,44`，電影 `188,18,64,44`。「類型」鈕取自 `layout genre` 行：`128,406,104,32`。

### 結果

| 項目 | 結果 | 判定 |
|---|---|---|
| (1) 節目 | 點頂端列「節目」：`page=shows open`，0.508 秒後 `page=shows ready … service=netflix rows=3 more=yes genres=3` | PASS |
| (1) 電影 | 點「電影」：`page=movies open`，0.502 秒後 `page=movies ready … service=netflix rows=3 more=yes genres=3` | PASS |
| (3) 主打區與排 | 截圖：頂端有主打區（片名、簡介、「播放」「更多資訊」），下面是「節目」標題、「類型」鈕與多排 | PASS |
| (3) 停留不開 | 滑鼠停在「類型」上 3.0 秒：log 沒有 `menu=genre open`，`layout genre … open=false` | PASS |
| (3) 點選才開 | 點「類型」：`menu=genre open items=3`，`layout genre … open=true`。截圖有選單（3 個假資料類型） | PASS |
| (3) 選 1 個類型 | 點第 1 項：`menu=genre pick index=0`，0.510 秒後 `page=genre open rows=3`。截圖的頁首是這個類型的名稱。按 `Esc` 回到節目頁 | PASS |
| (3) 載入更多排 | 節目頁：`page=shows more ready rows=2 total=5`、`rows=2 total=7`。電影頁相同（3 → 5 → 7 排）。假資料共 7 排，之後沒有再載入 | PASS |
| (6) 點卡片 | 節目頁點第 1 排第 3 張：`page=details open id=81007 kind=show`。電影頁：`page=details open id=81003 kind=movie` | PASS |
| (6) `Enter` | 2 頁都開啟詳細頁（`page=details open`） | PASS |
| (6) `Esc` 留在這一頁 | 關閉詳細頁後再按 `Esc`：`page=shows esc stay`、`page=movies esc stay`，截圖仍是該頁 | PASS |
| 沒有服務名稱與服務列 | 截圖的項目名稱是「節目」「電影」「類型」。頁面上沒有首頁的服務列 | PASS |
| UX-DETAIL-LINKS 的類型頁沒有退步 | 搜尋「連結測試電影」，點右欄第 1 個類型（`genre:8001`）：`page=genre open rows=3`，`more` 到 `total=6`。`Esc` 回到詳細頁（`page=details resume id=90101`），再按 `Esc` 回到搜尋（`page=search back`） | PASS |

- 從類型頁按 `Esc` 回到節目頁時，log 仍寫 `page=home back top=0`，和 main 的報告相同（只有 log 的名稱不對）。
- 截圖只存在 qa 的暫存目錄，沒有進 repo。

## v0.19.0-rc.4 驗收（最終 rc）：Netflix 實測 (8)

- **版本：** v0.19.0-rc.4
- **執行檔：** `omniplay-rc`，`omniplay 0.1.0 (043bc511)`。內含 UX-NAV-GENRE-R3。
- **租約：** RC0190-RC4-NF（Netflix，lead 核准），2026-12-24 19:48。執行 1 次 `tools/nflease.py run`，不播放。log 寫檔前過濾，沒有截圖。
- **操作：**
  1. 點頂端列「節目」（150,40）。
  2. 點「類型」鈕（180,422），選第 1 項（228,462）。
  3. 按 `Esc`。
  4. 電影頁（220,40）做同樣的操作。

| 核對項目 | 結果 | 判定 |
|---|---|---|
| 節目頁 | `genre subgenres n=24`，`page=shows ready ms=3016 service=netflix rows=7 more=yes genres=24` | PASS |
| 電影頁 | `genre subgenres n=26`，`page=movies ready ms=2542 service=netflix rows=7 more=yes genres=26` | PASS |
| 「類型」鈕 | `layout genre button=128,406,104,32`，2 頁都有 | PASS |
| 開選單 | 點鈕：`menu=genre open items=24`（節目）、`items=26`（電影） | PASS |
| 選類型 | 選第 1 項：`menu=genre pick index=0`，`page=genre open rows=7`（節目）、`rows=4`（電影）。類型頁的卡片讀得到詳細資料 | PASS |
| 錯誤 | 沒有 GraphQL 錯誤，沒有 `BAD_REQUEST`、`failed` 的行 | PASS |

- 類型頁按 `Esc` 回到首頁（`page=home back top=0`），不是回到節目頁或電影頁。只記錄，不判定。
- log 沒有 manifest、license、`E123` 的行。報告不記類型名稱。
- **判定：** PASS。假資料也 PASS（上一節），UX-NAV-GENRE 在 rc.4 PASS。
