# qa 報告：DEF-NF-WEB-ORDER-SEARCH（帳號驗收 5）

- **Issue／PR：** issue #280，PR #285（合併 commit `6636518`）
- **版本：** platform 合併時 build 的執行檔（`../wt/platform-merge`，`src`、`Cargo.toml`、`Cargo.lock` 和 `6636518` 相同），複製到 qa 的 scratchpad。sha256 開頭 `b6f9635bd78f09cf`，30775320 bytes（和 platform 的新執行檔大小相同）。
- **日期：** 2026-12-17 05:23～05:28
- **判定：** **FAIL**。2 個詞的前 5 筆都和網頁版不同。

## 測試條件

- 網頁版：lead 開的 Netflix 測試瀏覽器（CDP 9336，無頭）。在設定檔選擇畫面選第 2 個設定檔（和 omniplay 相同，`remembered #2`）。5 個設定檔，沒有 PIN。
- 網頁版搜尋：點搜尋鈕，在 `navigation+actions+search+input` 逐字輸入（O2 的方法）。讀畫面上前 5 張卡片的名稱。
- omniplay：`omniplay catalog search <詞>`，經主 tree 的 `tools/headless.sh`。和網頁版同一個詞的搜尋同時開始。
- 2 個詞（O2 的詞）：「愛情」、「love」。各做 3 輪，每輪網頁版與 omniplay 各 1 次。
- 只開搜尋。非預期進入播放頁：0 次。沒有播放，沒有租約。
- 網頁版的請求：每輪都是 `SearchPageQueryResults`，persisted query version 102，同一次搜尋內 `session.id` 相同。輸出寫檔前的自我掃描 0 個命中。

## 結果：「愛情」

| 序 | 網頁版（第 1、3 輪相同） | omniplay 第 1 輪（05:24:33） | omniplay 第 2 輪（05:25:55） | omniplay 第 3 輪（05:26:49） |
|---|---|---|---|---|
| 1 | 愛情怎麼翻譯？ | 秒殺愛情 | 愛情怎麼翻譯？ | 秒殺愛情 |
| 2 | 愛情發芽中 | 愛情發芽中 | 愛情沒有神話 | 愛情發芽中 |
| 3 | 秒殺愛情 | 愚者之夜 | 熾夏 | 愚者之夜 |
| 4 | 夢響年代 | 愛情怎麼翻譯？ | 愛情而已 | 愛情怎麼翻譯？ |
| 5 | 愛情的溫度 | 上流愛情 | 愛情設計 | 上流愛情 |

- 網頁版第 1、3 輪的前 5 筆相同，順序相同。第 2 輪網頁版的讀取失敗（見下方）。
- omniplay 和網頁版共同的片：第 1、3 輪 3 筆（愛情怎麼翻譯？、愛情發芽中、秒殺愛情），順序不同。第 2 輪 1 筆（愛情怎麼翻譯？）。
- 改前（O2，v0.4.0-rc.1）是 4 筆共同。
- omniplay 3 輪的結果不一樣：第 1、3 輪相同，第 2 輪不同。O2 時 omniplay 2 次的結果相同。
- omniplay 每輪都是 47 筆。

## 結果：「love」

| 序 | 網頁版（2 輪相同） | omniplay（3 輪相同） |
|---|---|---|
| 1 | Love | 愛（`80026506`） |
| 2 | Love, Death & Robots | 裂愛關係（`81365135`，電影） |
| 3 | Can This Love Be Translated? | 愛情的溫度（`80999068`） |
| 4 | Temperature of Love | First Love 初戀（`81137509`） |
| 5 | Love Next Door | 媽媽朋友的兒子（`81739044`） |

- 網頁版的「love」結果顯示英文片名，omniplay 顯示中文片名。網頁版的卡片沒有片子 id，所以只能用片名對照。
- 對照：
  - Can This Love Be Translated? 是「愛情怎麼翻譯？」（O2 時 2 邊都有）。這部不在 omniplay 的前 5 筆。
  - Temperature of Love 是「愛情的溫度」：網頁版第 4，omniplay 第 3。
  - Love 是「愛」、Love Next Door 是「媽媽朋友的兒子」 **[不確定]**（只依片名的意思）。
  - Love, Death & Robots 不在 omniplay 的前 5 筆。裂愛關係、First Love 初戀不在網頁版的前 5 筆。
- 共同的片最多 3 筆，順序不同。
- omniplay 每輪都是 47 筆。

## 判定

- 驗收 5（`docs/triage/DEF-NF-WEB-ORDER.md` 第 7.4 節：前 5 筆相同，順序也相同）：2 個詞都不符合。**FAIL**。
- 第 5.2 節的舊條件也不符合：共同數量要 ≥ 網頁版 2 次相同數量（5 筆）。

## 其他觀察

- omniplay 沒有印出略過種類的 log 行（第 8.2 節第 4 項）。每輪都是 47 筆，網頁版 O3 的片子 section 是 48 個 **[不確定]**（omniplay 是否略過 1 個，log 看不出來）。
- 網頁版第 2 輪：讀取片子 id 的腳本有語法錯誤，前 5 筆沒有讀到。修正後做第 3 輪。第 2 輪 omniplay 的結果照實列出。

## 沒有驗證的項目

- 驗收 1～4（單元測試、clippy、regress）：以 platform 的結果為準（`docs/test-reports/DEF-NF-WEB-ORDER-SEARCH.md`：lib 725 passed，`summary pass=16 diff=0`）。
- omniplay 送出的請求本文：qa 沒有讀 omniplay 的請求內容。

## 原始資料

- qa scratchpad 的 `srch/run.sh`、`srch/*a5.json`、`srch/*zh.txt`、`srch/*en.txt`、`uxobs/web_a5.mjs`（本機，沒有 commit）。設定檔名稱只在 scratchpad 的 `srch/gate.json`。

## Redo：帳號驗收 2（2026-12-17，`b60c2ee`）

- **Issue／PR：** issue #280，PR #289（合併 commit `b60c2ee`）。
- **版本：** platform 合併時 build 的執行檔（`src`、`Cargo.toml`、`Cargo.lock` 和 `b60c2ee` 相同，30884176 bytes，和 platform 報告的改後大小相同），複製到 qa 的 scratchpad。sha256 開頭 `99a2aab504df5ab6`。
- **日期：** 2026-12-17 07:13～07:16。
- **判定：** **PASS**（REQ-MSV-010 的 2 項，triage 10.4 節第 2、3 項也符合）。

### 測試條件

- 網頁版：9336（無頭，設定檔 #2，預設語言）。逐字輸入搜尋詞，讀最後 1 個 HTTP 200 的 `SearchPageQueryResults` 回應，取 section 1 每個 entity 的第 1 個 `videoId`（O4、O5 的方法）。
- omniplay：`omniplay catalog search <詞>`，經主 tree 的 `tools/headless.sh`。網頁版開始後 10 秒（「愛情」）與 23 秒（「love」）執行，和網頁版在同一分鐘內。
- 3 輪，每輪間隔約 1 分鐘。只開搜尋，沒有播放，沒有租約。寫檔前的自我掃描 3 次都是 0 個命中。

### 結果

| 輪 | 時間 | 「愛情」前 5 個 | 「love」前 5 個 |
|---|---|---|---|
| 網頁版 1、2、3 | 07:13、07:14、07:15 | `81697769`、`81989515`、`82175564`、`81987919`、`80999068` | `80026506`、`81365135`、`80174608`、`81697769`、`81739044` |
| omniplay 1、2、3 | 07:13、07:14、07:15 | 和網頁版相同，順序相同 | 和網頁版相同，順序相同 |

- (1) omniplay 自己穩定：2 個詞的 3 輪前 5 個都相同，順序也相同。PASS。
- (2) 和網頁版比對：每輪 5 個都相同（要求至少 4 個），順序也相同。PASS。
- 前 10 個：6 組中有 5 組完全相同。第 2 輪「love」的第 7～10 個不同：網頁版是 `81340910`、`81137509`、`81991076`、`80168068`，omniplay 是 `81914565`、`81340910`、`81137509`、`80168068`。
- omniplay 每次 48 筆（改前 47 筆）。
- 網頁版「love」的畫面仍然不顯示回應第 2 個的 `81365135`（O4 第 3 項）。

### 原始資料

- qa scratchpad 的 `srch/redo.sh`、`srch/redo-web*.json`、`srch/redo-zh*.txt`、`srch/redo-en*.txt`（本機，沒有 commit）。

## v0.5.0-rc.1 重測

- **版本：** v0.5.0-rc.1（`0121c5a4`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `af6eb69ae0a11b30`）
- **判定：** PASS（不用帳號的範圍，帳號實測另記）
- **日期：** 2026-12-17 23:42
- **執行環境：** 新的暫時 HOME 與 XDG_*，主 tree 的 tools/headless.sh，`OMNIPLAY_NO_AUDIO=1`。假資料 rc 的 `tests/fixtures/browse`。負載（loadavg 1 分鐘）24.30～22.60

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| 第 1 輪驗收 1：本文和網頁版相同 | PASS | 引用 rc 的 `cargo test`（`docs/releases/v0.5.0-rc.1.log`）：`catalog_gql::tests::body_matches_web_ui ... ok` |
| 第 1 輪驗收 2：其他種類 | PASS | `catalog::tests::search_graphql_other_video_kinds ... ok`、`catalog_gql::tests::parse_keeps_video_kinds_in_order ... ok`、`catalog_gql::tests::keep_titles_by_falcor_kind ... ok` |
| 第 1 輪驗收 3：`session.id` | PASS | `catalog_gql::tests::session_id_same_for_all_searches ... ok` |
| Redo 驗收 1：header 與網頁版相同 | PASS | `catalog_gql::tests::headers_match_web_ui ... ok`、`headers_without_ui_version_skip_app_version ... ok`、`uri_component_like_javascript ... ok` |
| 其他搜尋測試 | PASS | `search_graphql_request_order_and_titles ... ok`、`search_graphql_limit_and_missing_videos ... ok`、`search_graphql_empty_and_errors ... ok`、`search_graphql_404_refreshes_site_once ... ok`、`errors_are_short_and_clean ... ok`、`uuid_v4_format ... ok` |
| 假資料的搜尋頁（冒煙測試） | PASS | `profile service=netflix switch #1`、`t=4.000 page=search open`、`t=8.000 script key=escape`、`t=9.000 quit via=Q`、`exit=0`。`panic` 0 行 |
| 全部測試 | PASS | 引用 rc 的 `cargo test`（`docs/releases/v0.5.0-rc.1.log`）：lib `test result: ok. 811 passed; 0 failed; 4 ignored`，`omniplay` 執行檔 `24 passed; 0 failed` |

冒煙測試的指令：

```
NFVIEW_UI_SCRIPT='2:key=enter;4:key=slash;8:key=escape;9:key=q' \
  tools/headless.sh ~/.local/bin/omniplay-rc browse --fake <rc 的 tests/fixtures/browse>
```

- 合併時的腳本中間有省略（`…`）。本次只開搜尋頁再關閉。`key=` 不輸入文字，所以沒有送出搜尋。`--fake` 的搜尋流程不經過本任務改的 GraphQL 程式。

### 帳號實測，qa 另做

- Redo 驗收 2（REQ-MSV-010）：要 Netflix 帳號（不播放，不用租約）與 lead 開的網頁版測試瀏覽器。「愛情」、「love」各 3 輪，`omniplay catalog search <詞>` 的前 5 個 id 和網頁版相同、順序相同。

## v0.5.0-rc.2

- **版本：** v0.5.0-rc.2（`a5726faa`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `06c2093d36dfa860`）
- **判定：** 引用 v0.5.0-rc.1 的結果（上一節）。
- **日期：** 2026-12-18
- **理由：** rc.1 到 rc.2 只多 1 個 commit `a5726faa`（DEF-NAVBAR-HIGHLIGHT）。它只改 `src/browse.rs`（1 行）與 `src/browse_home.rs`（詳細頁的導覽列反白）。本任務的驗收不含導覽列反白，所以沒有重跑。
- **rc.2 的 `cargo test`：** `docs/releases/v0.5.0-rc.2.log`，lib `812 passed; 0 failed; 4 ignored`，`omniplay` 執行檔 24 passed。

### 帳號實測：Redo 驗收 2（2026-12-18，租約 NF-ACCT-1218）

- **執行檔：** `~/.local/bin/omniplay-rc`（v0.5.0-rc.2，sha256 開頭 `06c2093d36dfa860`）。
- **方式：** 和 2026-12-17 的 Redo 相同，做 1 輪。網頁版：9336，逐字輸入搜尋詞，讀最後 1 個 HTTP 200 的 `SearchPageQueryResults` 回應，取 section 1 每個 entity 的第 1 個 `videoId`。omniplay：`omniplay-rc catalog search <詞>`，經 `tools/nflease.py run` 與主 tree 的 `tools/headless.sh`。只開搜尋，沒有播放。
- **判定：** PASS。

| 詞 | 網頁版（時間） | omniplay（時間） | 前 5 個 | 前 10 個 |
|---|---|---|---|---|
| 愛情 | 17:46:40 | 17:46:30 | `81697769`、`80999068`、`81989515`、`83132023`、`81999679`，2 邊相同，順序相同 | 10 個相同，順序相同 |
| love | 17:46:59 | 17:46:44 | `80026506`、`81365135`、`80174608`、`81697769`、`81137509`，2 邊相同，順序相同 | 10 個相同，順序相同 |

- omniplay 2 個詞都是 48 筆。網頁版 section 1 都是 48 個 entity。
- 寫檔前的自我掃描是 0 個命中。

## v0.5.0-rc.3

- **版本：** v0.5.0-rc.3（`d5867fa3`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `d65df4a29211b955`）
- **判定：** 引用上一節 v0.5.0-rc.2 的結果。
- **日期：** 2026-12-18
- **理由：** rc.2 到 rc.3 只多 1 個 commit `d5867fa3`（DEF-BACK-SHRINK）。它只改 `src/ui.rs`（視窗最大化時不拖動）與 `docs/usage.md`（1 行）。照 `handoff/RC-v0.5.0-pm.md` 第 12 節，沒有重跑。
- **rc.3 的 `cargo test`：** `docs/releases/v0.5.0-rc.3.log`，lib `813 passed; 0 failed; 4 ignored`，`omniplay` 執行檔 24 passed。
