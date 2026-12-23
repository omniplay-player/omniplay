# DEF-HOVERCARD-META：展開卡片的分級、季數或片長、類型

需求：REQ-UX-004 第 (4) 項、REQ-STY-005。issue #496。做法：lead 決定 154 與補充（選 A）。

v0.10.0 的展開卡片，按鈕下面只寫種類與電影的長度，例如「影集」。本任務在同 1 行補上分級、季數或片長、類型。

## 1. 資料來源

卡片原本只讀「目前這一集」（`Job::Current`）。這個請求沒有分級、季數、類型。所以卡片開始展開時，另讀 1 次詳細資料（`Source::details`），影集與電影都讀。

| 項目 | 規則 |
|---|---|
| 何時讀 | 卡片開始展開（`card open start`）的那 1 格。滑鼠只是經過、沒有開始展開時不讀。 |
| 讀幾次 | 依服務與片子 id 快取（`Model::card_info`）。同一部片只讀 1 次。 |
| 快取保留多久 | 到這個服務的首頁重新載入（`home_current`）。重新載入後清空，舊的回覆丟棄。 |
| 請求內容 | 和詳細頁相同的 `details`。不改 `src/catalog.rs` 的請求。Netflix 的 catalog 依 id 快取 `details` 1 小時，之後開詳細頁不再送請求。 |
| 類型 | 用 `Details.extra.genres`。Netflix 的 `details` 沒有類型（類型在 `DetailModal`），本任務不讀 `detail_more`，所以 Netflix 不畫類型（決定 154 補充）。服務有給類型時才畫。 |

工作的做法：新增卡片用的工作 `Job::CardDetails(TitleKey)`，不用 `Job::Details`。

- 理由：`Job::Details` 在詳細頁的佇列，回覆會換掉詳細頁的內容。開新的詳細頁時，程式丟棄這個回覆。卡片的讀取和詳細頁要互不影響，所以分開。
- `Job::CardDetails` 和 `Job::Current` 相同：用 `Slot::Card` 的世代（每個服務 1 個），不排隊，送出就開始（`unqueued`）。回覆用 `Reply::Details`。

每部片展開時多 1 次 `details`。目前集的請求（`Job::Current`）不變。

## 2. 顯示

位置：按鈕下面的第 1 行（原本「影集」的那 1 行，`card_line_tops` 的 `facts`）。只用這 1 行，所以卡片的大小、按鈕、集名與進度條的位置都不變。

內容依序是：

1. 分級，例如 `13+`。畫在框內，和詳細頁的分級相同。
2. 影集：`N 季`（REQ-UX-004 驗收的寫法，例如「2 季」）。電影：片長，例如「1 小時 30 分鐘」、「45 分鐘」。
3. 類型，最多 3 個，用 `・` 隔開。

季數或片長與類型之間用全形空白 `　` 隔開。範例（`[ ]` 是框）：`[13+]　2 季　劇情・冒險`。

| 部分 | 字級 | 顏色 | 來源 |
|---|---|---|---|
| 分級 | `detail::FONT_BADGE`（13），白色 | 框 `detail::BADGE_RING`，粗 1，圓角 `detail::RADIUS_BADGE`（3），左右內距 `detail::BADGE_PAD`（6），上下各多 2 | 和詳細頁、類似影片卡片的分級相同（`browse_details::draw_facts`） |
| 框與後面文字的間距 | | `detail::FACT_GAP`（8） | 詳細頁 |
| 季數或片長 | `FONT_CARD_LINE`（16） | `CARD_TEXT`，rgb(188, 188, 188) | REQ-STY-005 資訊文字 |
| 類型 | `FONT_CARD_LINE`（16） | 白色，rgb(255, 255, 255) | REQ-STY-005 類型文字 |

分級用框的理由：網頁版的卡片與詳細頁，分級都在框內。omniplay 的詳細頁與類似影片卡片也已經這樣畫。REQ-STY-005 沒有卡片分級框的數值，所以用詳細頁的數值。

- 行高是 `CARD_LINE_H`（21，REQ-STY-005 類型文字的 20.8 取整數）。
- 整行太長時，截在卡片內（1 行，不換行）。
- 類型的白色用 `Color32::WHITE`。卡片的圖片區沒有圖時，片名也用這個顏色。`src/theme.rs` 不在本任務的範圍，所以不新增常數。

### 2.1 各狀態

| 狀態 | 第 1 行 |
|---|---|
| 還沒讀到（讀取中） | 原本的文字：`影集`，或 `電影　1 小時 30 分鐘` |
| 讀到 | 第 2 節的內容。全部項目都沒有資料時，用原本的文字。 |
| 讀取失敗 | 原本的文字。log 印 1 行，不印片名。首頁重新載入前不再讀。 |

- 某一項沒有資料時，只略過那一項，不留空白。例如沒有分級：`2 季　劇情`。
- 季數是 0 或沒有時略過。片長用詳細資料的，沒有時用首頁資料的。
- 影集或電影依詳細資料的種類（DEF-DSN-SHOWKIND：Disney+ 的卡片種類可能是錯的）。
- 讀到時不再寫「影集」、「電影」2 個字（網頁版的卡片沒有種類文字）。
- 框在這 1 行內垂直置中。框的高度（約 19）小於行高 21，所以行高不變。

### 2.2 各服務

| 服務 | 分級 | 季數 | 片長 | 類型 |
|---|---|---|---|---|
| Netflix | `maturity` | `seasonCount` | `runtime` | 不畫（本任務不讀 `DetailModal`） |
| Disney+ | `ratingInfo.rating.text` | 季的數量 | `runtime.runtimeMs` | `details` 沒有，不畫 |
| 假資料 | `maturity` | 季的數量 | `runtime_s` | `genres` |

## 3. log

不印片名。

- 送出：`card details request service=<服務> id=<id>`
- 讀到：`card details ready service=<服務> id=<id> maturity=<yes|no> seasons=<數量或 ->  genres=<數量>`
- 失敗：`card details failed service=<服務> id=<id> (<錯誤>)`
- 設 `NFVIEW_UI_LAYOUT=1` 時，完全展開後內容改變的那 1 格：`[ui] card facts id=<id> text=<第 1 行>`。分級寫成 `[13+]`，各部分用 `　` 隔開。

## 4. 測試

`cargo test` 涵蓋：

- 文字（`browse_home`）：資料齊全的影集與電影、沒有分級、沒有季數、類型超過 3 個、讀取中與失敗用原本的文字。
- 畫法（`browse_home`）：讀到前後，卡片、按鈕、集名與進度條的位置相同。分級與類型在同 1 行。
- 讀取（`browse`）：
  - 滑鼠經過 5 張卡片、都沒有開始展開：沒有 `CardDetails`。
  - 同一張卡片展開 2 次：只有 1 個 `CardDetails`。
  - 讀取失敗：狀態是失敗，卡片用原本的文字，log 1 行，沒有片名。
  - 首頁重新載入：快取清空，舊的回覆丟棄。

假資料（`tests/fixtures/browse/gen-ux-card.py` 產生 `titles-ux-card.json`，在「卡片測試」排）：

| id | 種類 | 分級 | 季數或片長 | 類型 | 用途 |
|---|---|---|---|---|---|
| 89302 | 影集 | 普遍級 | 2 季 | 2 個 | 資料齊全 |
| 89303 | 影集 | 普遍級 | 1 季 | 4 個 | 只畫 3 個 |
| 89304 | 電影 | 普遍級 | 1 小時 40 分鐘 | 1 個 | 電影 |
| 89305 | 影集 | 沒有 | 1 季 | 沒有 | 沒有分級 |

讀取失敗：`config.json` 的 `fail` 加 `{"op": "details", "from_s": 0, "to_s": 600}`。詳細頁的讀取也會失敗。

截圖：用 `tools/headless.sh` 開 `browse --fake tests/fixtures/browse`，暫時的 HOME、XDG_CONFIG_HOME、XDG_DATA_HOME。截 1 部影集、1 部電影的展開卡片。
