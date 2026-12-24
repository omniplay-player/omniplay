# UX-MOCKUP-MERGED：整合介面示意稿

來源：issue #608、lead 交接單（2026-12-24）。示意稿是 `docs/design/UX-MOCKUP-MERGED.html`。只有文件，不改程式。

## 目的

現在的介面依服務分區。使用者想先看 2 個服務合併顯示的樣子，再逐項決定要不要做。稿裡有 6 項（第 0 項是第 2 版加的模式切換），每項選「要」「不要」「改成…」並可寫備註。結果交 sa 寫 REQ，pm 再排任務。

## 界線

- 來源標示只用純文字（REQ-MSV-004、REQ-UX-050）。文字顏色和其他介面文字相同。
- 卡片用灰色方塊代替海報。沒有服務的標誌、品牌配色、專用字型。
- 現有請求拿不到的資料，稿裡標「需要新請求，未確認可行」。

## 資料來源

| 項 | 稿裡用到的資料 | 來源（現有請求或觀察紀錄） | 拿得到嗎 |
|---|---|---|---|
| 1 繼續觀看 | 片名、海報、進度條 | `TitleRef.bookmark_s`、`runtime_s`（`src/catalog.rs`）。Disney+ 的 `CONTINUE_WATCHING_SET`（`src/disney_catalog.rs`，`docs/qa/DSN-PROGRESS-READ.md` 第 5 項）。Netflix 首頁 `continueWatching` 排（`docs/requirements/multi-service.md` REQ-MSV-001）。進度條樣式照 `docs/qa/UX-OBS-3.md` 第 4 節補充 | 可以 |
| 1 繼續觀看 | 排序 | 不加請求：各自保留服務給的順序，1:1 交錯；omniplay 播過的片用本機最後播放時間排前面。`TitleRef` 沒有最後觀看時間，依時間排序需要新請求 | 待 triage 確認（`docs/triage/UX-MERGED-DATA.md`）。依服務時間排序：需要新請求，未確認可行 |
| 2 首頁各排 | 排名稱、排內卡片 | `Row.context`、`Row.name`、`Row.items`（`src/catalog.rs`）。截圖來自 `browse --fake tests/fixtures/browse`，Netflix 與 Disney+ 的假資料各自分區 | 可以 |
| 2 首頁各排 | 兩邊同類排的對照 | 兩邊排名稱不同（假資料：「熱門話題」「精選推薦」「新上架電影」）。對照表要自己定 | 不是請求問題，要設計對照表 |
| 3 我的片單 | 清單內容 | Netflix 的「我的清單」排、Disney+ 的「片單」（假資料 `page-my.json`、`disney-page-my.json`）。截圖見稿 | 可以 |
| 3 我的片單 | 排序 | 各自保留服務給的順序，再交錯。現有欄位沒有加入時間 | 待 triage 確認。依加入時間排序：需要新請求，未確認可行 |
| 4 搜尋 | 結果清單、來源 | `Source::search` 回 `Page<TitleRef>`（`src/service.rs`），每個服務各 1 次。REQ-MSV-010、011、012 | 可以 |
| 4 搜尋 | 排序 | 各自保留服務給的順序，再交錯。沒有可跨服務比較的相關度分數 | 待 triage 確認。真正的相關度混排：需要新請求，未確認可行 |
| 5 節目、電影頁 | 2 種模式下的畫法 | REQ-UX-091（`docs/requirements/ux-flow.md`）、`docs/qa/UX-NAV-DSN-GRID.md`（Disney+ 被往下推、點不到的原因） | 文件 |

網頁版的觀察：這份稿沒有新做網頁版觀察。版面規則（卡片尺寸比例、進度條位置、卡片間距）照 `docs/qa/UX-OBS-3.md`。網頁版有沒有「合併 2 個服務」的畫面不適用，因為網頁版只有 1 個服務。

## 現有畫面截圖

用 `tools/headless.sh` 加 `browse --fake tests/fixtures/browse`，暫時的 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`，用 `NFVIEW_UI_SCRIPT` 的 `shot=` 取圖。截圖縮成寬 640 的 JPEG，直接嵌在 HTML 裡。截了 4 張：首頁、我的清單、搜尋、電影頁。

## 第 2 版：模式切換（第 0 項）

- 使用者可以在「合併」與「拆開」之間切換。拆開＝現在的畫面，合併＝第 1～5 項畫的樣子。
- 切換位置有 2 個方案並排：A 頂端列（每頁可見，1 次點擊；窄視窗要收進選單）、B 設定畫面（頂端列不變，要多點幾次）。表單另問預設模式與是否記住上次選擇。
- 每個項目都畫 2 種模式，第 5 項末尾有一覽表。
- 只有 1 個服務時，2 種模式沒有差別，不顯示切換。
- 排序改用不加請求的做法，一律標「待 triage 確認」。

## 各項的設計要點

1. 繼續觀看：頂端 1 排。卡片下方一行純文字來源，進度條照現有樣式。排序：各自保留服務給的順序，1:1 交錯；omniplay 播過的片用本機最後播放時間排最前面。
2. 首頁：同類的排混成 1 排，其餘排不動。「前 10 名」這類排名排不混。混合排只用已載入的排組成。一個服務慢時，另一個服務的卡片先顯示。
3. 我的片單：1 個格狀列表。可選頁首「全部｜Netflix｜Disney+」篩選（純文字）。
4. 搜尋：1 個結果格，各自保留服務的順序再交錯。同名片不合併（REQ-MSV-003），相鄰出現。一個服務失敗時，結果上方加 1 行提示（REQ-MSV-011）。
5. 節目、電影頁：A 兩種模式都用服務切換、B 拆開用切換且合併混合（建議）、C 拆開回到上下堆疊（不建議，會讓 REQ-UX-091 要解的問題回來）。B 的風險：要把 Netflix 的往下載入和 Disney+ 的格狀頁分頁（REQ-UX-090）合成 1 條流。

## 後續

- 使用者的勾選結果寫在 `confirmations` 紀錄檔。結果交 sa 寫 REQ，pm 排任務。
- 不加請求的排序是否可行，等 triage（`docs/triage/UX-MERGED-DATA.md`）。要依時間排序時，另外查 Netflix 與 Disney+ 有沒有可讀的最後觀看時間與加入時間。
