# qa：Y-SHORTS-SHELF（#1193，PR #1194）

- 日期：2026-12-29
- 版本：main eeb9cd5c 的 release build（用 `git archive` 取出後建置）。
- qa-p 沒有起（API 額度不足），所以由 qa 實測。不用租約。
- 依據：issue #1193 的驗收、REQ-YT-200～203、`docs/design/Y-SHORTS-SHELF.md` 第 8 節、`pm-1193-qa.md`。

## 結論

| 項目 | 結果 |
|---|---|
| 驗收 3：假資料的版面，1920x1080 與 1280x720 | 通過 |
| 驗收 2：鍵盤（上下鍵進出 Shorts 列，左右鍵在卡片之間移動） | 通過 |
| 真的首頁：有 Shorts 區塊，`skipped shorts=` 不算它們 | 通過 |
| 真的首頁：按 Shorts 卡片在展開卡播放，播完不接下一部 | 通過 |
| 真的首頁：區塊的位置（REQ-YT-201 (a)） | 不符，見第 2.2 節。已交 triage |

## 1. 假資料（`browse --fake`）

### 1.1 做法

- 複製 `tests/fixtures/browse` 到暫時的目錄，在 `youtube-home.json` 加 `shorts`：
  - 第 1 個區塊：`row=1`，9 張。第 1、3、5、7、9 張有 `badge: "New"`。
  - 第 2 個區塊：`row=3`，3 張，沒有徽章。
- 縮圖用 fixture 的 16:9 圖（`backdrops/b0.png` 到 `b2.png`）。
- 用暫時的 HOME 與 XDG 目錄，`tools/headless.sh` 跑 `browse --fake <複本>`，設 `NFVIEW_UI_LAYOUT=1`。
- 1920x1080 用腳本的 `size=1920,1080`。1280x720 是預設的視窗大小。
- 用腳本的 `shot=` 存程式自己的畫面，只看假資料。截圖不進 repo。

### 1.2 版面

| 項目 | 1280x720 | 1920x1080 |
|---|---|---|
| log | `shelves=2 short=179x269` | `shelves=2 short=300x450` |
| 縮圖比例 | 179:269 = 0.665（2:3） | 300:450 = 0.667（2:3） |
| 卡片的左緣（截圖） | 289、484、679、874、1069 | 308、624、940、1256、1572 |
| 卡片間距 | 195 − 179 = 16 | 316 − 300 = 16 |

- 每列一般影片是 2 張（`cols=2`）。
- 第 1 個區塊在第 1 列影片（2 張）的下面，第 2 個區塊在第 3 列影片（6 張）的下面。區塊都佔 1 整列的寬度。
- 第 1 個區塊畫 5 張（`短片標題 1` 到 `5`），第 6 到 9 張沒有畫。
- 第 2 個區塊畫 3 張，靠左，卡片寬度和第 1 個區塊相同。
- 有 `badge` 的第 1、3、5 張在縮圖左上角畫了 `New`，第 2、4 張沒有畫。
- 卡片由上到下是縮圖、標題、觀看次數（`1K views`）。沒有頻道名稱、長度、進度條。
- 標題列是純文字 `Shorts`，沒有圖示，右邊沒有選單按鈕。
- 區塊的上下各有 1 條分隔線。
- 判定：通過。

### 1.3 鍵盤（1280x720）

| 按鍵 | log |
|---|---|
| 在第 1 列第 2 張（`focus=1`）按 `Down` | `shelf_focus=0,3` |
| `Right` | `shelf_focus=0,4` |
| 再按 4 次 `Right` | 沒有改變，停在第 5 張 |
| `Left` | `shelf_focus=0,3` |
| `Enter` | `youtube open video=short-4`，`player overlay size=card` |
| `Esc` 後按 `Down` | `focus=3`，離開區塊，回到一般影片 |
| 再按 2 次 `Down` | `focus=5`，之後 `shelf_focus=1,2`（第 2 個區塊的最後 1 張） |
| `Up` | 離開區塊，`shelf_focus` 不再出現 |

- 從一般影片按 `Down` 進入區塊時，焦點到水平位置最近的卡片。
- 判定：通過。

## 2. 真的首頁

### 2.1 未登入

- 用暫時的 HOME 開 `browse`，點 YouTube。log 是 `loggedOut=true`，回應有 `feedNudgeRenderer`，`youtube reply page=home cards=0`。
- 未登入的首頁沒有影片也沒有 Shorts 區塊，所以這一項改用已登入的帳號做。

### 2.2 已登入（真的帳號）

- 用 `tools/headless.sh` 開 `browse`，用真的帳號，設 `NFVIEW_UI_LAYOUT=1`。只看 log，真的畫面不截圖。
- 視窗 1920x1080，`cols=2`。

| 項目 | log |
|---|---|
| 區塊 | 2 行 `[youtube] shorts shelf row=0 cards=9`（3 次開啟都相同） |
| 版面 | `items=21 cols=2 card=340x191 ... shelves=2 short=300x450` |
| `skipped` | 只有 `catalog skipped lockup kinds=[LOCKUP_CONTENT_TYPE_PLAYLIST:1]`。沒有 `live= shorts= members=` 的行，所以 `shorts=0` |

位置：
- 2 個區塊的 `row` 都是 0。程式把 2 個區塊都放在第 1 列影片的上面。
- 鍵盤的結果和這個相符：
  - 開啟時 `focus=0 scroll=0`。
  - 從第 1 列影片按 `Up`：`shelf_focus=1,0`，`scroll=599`。
  - 再按 `Up`：`shelf_focus=0,0`，`scroll=0`。
  - 從第 1 列影片按 `Down`：`focus=2`，`scroll=1198`，跳過 2 個區塊的高度。
- 網頁版的觀察，第 1 頁的 `rowIndex` 是 1 與 3，或 2 與 4（`docs/qa/Y-SHORTS-OBS.md` 第 1、5 節）。網頁版不會把 2 個區塊連在一起放在最上面。
- REQ-YT-201 (a) 要區塊前後都是一般影片的列。這次 2 個區塊連在一起，前面沒有影片。
- 原因沒有查。`src/youtube_catalog.rs` 約 1328 行在沒有 `rowIndex` 時用 0。程式收到的回應可能沒有 `rowIndex`，或值是 0。log 分不出是哪一種。
- 判定：不符。已交 triage 查原因。

按 Shorts 卡片：
- 從 `shelf_focus=0,1` 按 `Enter`：`youtube open video=srn5cx1IFcQ`，`player overlay size=card rect=198,104,1152x793`。
- `playing id=srn5cx1IFcQ`，`duration 61.895s`，沒有廣告。
- 播完：`ended (last frame stays; play button = replay) pos=61.976s`，`post-play screen shown`。之後 35.1 s 沒有新的 `playing`，沒有接下一部。
- 畫格：shown=1846，dropped=9（0.49%），62.45 s。`decode_errors=0`。
- 按 `Esc`：`play end ... via=Esc`，`player overlay close via=esc`。結束碼 0。
- 帳號在這部影片的觀看紀錄因此改變。
- 判定：通過。

## 沒有驗證的項目

- 驗收 1（`cargo test`）看 PR 的 CI。
- 接續頁的 Shorts：網頁版的接續頁沒有 Shorts 區塊（`docs/qa/Y-SHORTS-OBS.md` 第 5 節），程式這邊沒有看。
- 直式影片在展開卡的畫法只看了 log，沒有看畫面。

## 3. DEF-YT-SHORTS-ROW 修正後（#1197，PR #1198）

- 版本：main 3b0f89ab 的 release build。
- 驗收 3、4 要求未登入的真的首頁。未登入的首頁沒有影片也沒有 Shorts 區塊（第 2.1 節），所以改用已登入的真的帳號。用 `tools/headless.sh` 開 `browse`，設 `NFVIEW_UI_LAYOUT=1`。只看 log，真的畫面不截圖。
- 視窗 1920x1080，`cols=2`。開 3 次。每次從第 1 列影片往下按 8 次 `Down`，用 log 的焦點確認每列是影片還是區塊。

| 次 | 第 1 個區塊 | 第 2 個區塊 | 首頁卡片數 |
|---|---|---|---|
| 1 | `row=1 before=1 row_index=none` | `row=2 before=4 row_index=none` | 21 |
| 2 | `row=1 before=1 row_index=none` | `row=2 before=4 row_index=none` | 21 |
| 3 | `row=1 before=1 row_index=none` | `row=3 before=5 row_index=none` | 22 |

- 3 次都是 `row_index=none`：程式收到的回應沒有 `rowIndex`。triage 的推論成立（`docs/triage/DEF-YT-SHORTS-ROW.md` 第 2 節）。
- 2 個區塊的 `row=` 都不是 0，而且不同。
- 每個區塊各 9 張。3 次的 `cards=9` 都相同。

按 `Down` 的順序（第 1 次與第 2 次相同）：

| 按鍵 | 焦點 | 列 |
|---|---|---|
| 開啟時 | `focus=0` | 第 1 列影片 |
| `Down` | `shelf_focus=0,0` | 第 1 個區塊 |
| `Down` | `focus=2` | 第 2 列影片 |
| `Down` | `shelf_focus=1,0` | 第 2 個區塊 |
| `Down` | `focus=4` | 第 3 列影片 |

- 第 3 次：`focus=0`、第 1 個區塊、`focus=2`、`focus=4`、第 2 個區塊（`shelf_focus=1,0`）、`focus=6`。第 2 個區塊在第 3 列影片的下面，和 `row=3` 相同。
- 3 次都是區塊的前後都有影片的列，2 個區塊沒有連在一起（REQ-YT-201 (a)）。
- 3 次的結束碼都是 0。
- 這 3 次沒有看會員專屬影片的設定。log 的 `row=` 和用鍵盤數出來的列相同。
- 判定：驗收 3、4 通過。
