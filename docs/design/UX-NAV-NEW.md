# UX-NAV-NEW：頂端列的「最新熱門」頁（Netflix）

需求：REQ-UX-060 (2) 與驗收 (4)、(6)、(7)（`docs/requirements/ux-flow.md`）。issue #562。

來源：

- 網頁版紀錄：`docs/qa/NF-OBS-BATCH1.md` 第 67 項（請求、`falcorCache` 的鍵）。
- lead 決定 176 第 1 點（`handoff/KICKOFF-lead.md`）：GET `/latest`，前 4 排用頁面的快取，往下捲送 Falcor `locos`，不送 `CLCSInterstitialLolomo`。
- 共用的頁面元件：`docs/design/UX-NAV-GENRE.md`（`browse_feed.rs`）。

本任務不做：

- 片子的鈴鐺（UX-REMIND 還沒合併）。這一頁還沒上線的片，卡片照首頁的卡片處理。
- 通知鈴（UX-NOTIFY）、按照語言瀏覽（UX-NAV-LANG）、卡片圖改成 16:9（UX-CARD-ART）。
- Disney+ 沒有這一頁（`Source::pages` 不列）。

## 1. 頁面

頂端列的「最新熱門」是 `NavPage::New` 的分頁，行為和其他頂端列頁面相同（`browse_nav.rs`）：第一次點選才送請求，再點是原來的畫面；`Esc` 留在這一頁。

這一頁和節目、電影頁用同一個頁面元件（`browse_feed.rs`，`is_feed_tab`），只差 2 處：

```
頂端列
最新熱門                                    ← 標題 28 pt 白字，靠左。沒有「類型」按鈕
排 1：卡片 …                                ← 沒有主打區，直接是排
排 2 …
排 3 …
排 4 …
（往下捲）排 5 … 排 51
```

| 項目 | 值 |
|---|---|
| 標題 | 「最新熱門」（`NavPage::label`），字級和節目、電影頁相同，沒有服務名稱 |
| 主打區 | 沒有（`FeedPage::page.home.billboard` 是 None） |
| 「類型」按鈕與選單 | 沒有（`FeedPage::genres` 是空的，版面程式在沒有類型時不畫按鈕） |
| 排 | 照頁面的順序與數目，卡片和操作和首頁相同（REQ-UX-004、REQ-BRW-020、REQ-BRW-011）。每排只列回應給的片子，不向右載入更多 |
| 載入中、失敗 | 和節目、電影頁相同 |

排的名稱用 `componentSummary.displayName`。介面不用服務的名稱、標誌與品牌配色。

## 2. 資料與請求

| 步驟 | 請求 | 說明 |
|---|---|---|
| 開頁 | 1 次 GET `/latest` | 解析頁面內的 `netflix.falcorCache`（`netflix_latest::falcor_cache`）。`lolomoByCategory.comingSoon` 是指向 `locos.<loco id>` 的 ref。`locos.<loco id>` 的第 0 到 3 排是前 4 排：每排指向 `lists.<id>`，名稱在 `componentSummary`，片子在 `videos.<id>.itemSummary`。前 4 排不另送請求 |
| 往下捲到最後 1 排 | 1 次 Falcor `POST pathEvaluator` | 3 個 `path`，照網頁版（見下）。第 4 到 50 排各 0 到 20 張。只送 1 次：回應涵蓋第 4 到 50 排，之後 `more` 是 None |
| `CLCSInterstitialLolomo` | 不送 | omniplay 用不到它的回應（決定 176 第 1 點） |

3 個 `path`（`netflix_latest::more_paths`，`<loco id>` 是頁面給的）：

1. `["locos", <loco id>, {"from":4,"to":50}, "componentSummary"]`
2. `["locos", <loco id>, {"from":4,"to":50}, "page", 0, {"from":0,"to":20}, "itemSummary"]`
3. `["locos", <loco id>, {"from":4,"to":50}, "page", 0, {"from":0,"to":20}, "reference", ["availability","episodeCount","inRemindMeList","queue","summary"]]`

做法：

- `Catalog::latest`（`catalog.rs`）：GET、解析、回 `FeedPage`（沒有主打區、沒有類型）。`more` 是 `GenreMore { page_id: "locos:<loco id>", after: "4" }`，`Source::genre_more` 看 `locos:` 字首分到 `Catalog::latest_more`。這樣 `Job::PageMore` 與 `feed_check` 不用改。
- 卡片取 `itemSummary` 的 `title`、`type`、`boxArt`（`item_summary_title`），沒有的片子退回 `summary`（`parse_title`）。不另送 `videos` 請求，只用網頁版送的請求（決定 74）。
- `itemSummary` 的欄位名稱和 `boxArt` 沿用人物頁（`Catalog::person`）的讀法 **[不確定]**：qa 用 Netflix 實測時核對，不符時只改 `row_of`。

log 只印數量：`[catalog] latest page rows=<n> more=<yes|no>`、`[catalog] latest rows=<n>`、`page=new more`。不印片名、片子 id、loco id。

## 3. 假資料與驗證

`tests/fixtures/browse/gen-ux-new.py` 產生 `latest.json`（格式同頁面檔，`rows`）：6 排。`page-new.json` 仍是頁面檔：拿掉它，頂端列不顯示這一項（REQ-UX-060 驗收 (7)）。拿掉 `latest.json`，這一頁是 `page-new.json` 的排，沒有 `more`。

- 前 4 排是頁面快取：log `[fake] latest page get rows=4`，1 行，對應 1 次 GET。
- 第 5、6 排是 Falcor 請求：log `[fake] latest locos path from=4 to=50 rows=2`，往下捲到最後 1 排才出現，只 1 次。
- 假資料沒有 `CLCSInterstitialLolomo`，log 也沒有。

驗證（`NFVIEW_UI_LAYOUT=1 tools/headless.sh ./target/release/omniplay browse --fake tests/fixtures/browse`，暫時的 HOME、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`）：

1. 用 `NFVIEW_UI_SCRIPT` 點頂端列的「最新熱門」（座標取 `[ui] layout bar` 行）。2 秒內出現 4 排，標題「最新熱門」，沒有主打區，沒有「類型」按鈕（`[ui] layout genre` 行不出現）。log 有 1 行 `latest page get rows=4`，沒有 `locos`。
2. 往下捲（`wheel=`）到第 4 排之後：log 有 1 行 `latest locos path from=4 to=50`，排數 4 增加到 6，再捲不再增加。
3. 點 1 張卡片與按 `Enter`：開詳細頁，`Esc` 回到這一頁。

單元測試：

- `netflix_latest.rs`：從頁面的 `falcorCache` 取 loco id 與前 4 排；3 個 `path` 的鍵和範圍；第 4 排起的列；JS 跳脫字元。
- `catalog.rs`：`latest_page_reads_the_page_then_one_falcor_request`（1 次 GET、前 4 排 0 次 Falcor、1 次 Falcor 的 `path` 和網頁版相同、沒有 `CLCSInterstitialLolomo`、log 沒有名稱與 id）、`latest_page_errors`。
- `browse_feed.rs`：`latest_page_is_a_feed_page_without_billboard_and_menu`、`latest_page_without_the_file_is_a_plain_page`。

截圖在 `docs/design/UX-NAV-NEW/`，只有假資料。
