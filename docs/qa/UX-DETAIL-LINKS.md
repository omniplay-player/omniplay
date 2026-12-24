# qa 報告：UX-DETAIL-LINKS

- **Issue：** #528（PR #538）
- **合併 commit：** `df4bcee1`（0.18.0）。測試報告 `docs/test-reports/UX-DETAIL-LINKS.md`。
- **執行檔：** main `df4bcee1` 用 `git archive` 取出後 build（32893032 bytes）。
- **版本：** v0.18.0-rc.3（`b5411412`，`omniplay-rc`）。rc.1（`d69d90fb`）的結果在下方各節，rc.2（`b87c9daa`）的結果在「rc.2 重測」。
- **rc.1：** `d69d90fb`。`df4bcee1` 與 `d69d90fb` 的 `src`、`tests`、`cdm`、`Cargo.toml`、`Cargo.lock` 相同。
- **日期：** 2026-12-24
- **判定：** PASS（rc.3）。類型頁與節目性質頁都開得起來，往下捲會載入更多排。見「rc.3 重測」。
- **rc.2 的判定：** FAIL。類型頁與節目性質頁開不起來（伺服器回 `BAD_REQUEST`）。
- **rc.1 的判定：** FAIL。假資料的 (1)～(7) 都 PASS。Netflix 實測 (9)：人物頁 PASS，類型頁與節目性質頁 FAIL（`GetGenreUnifiedEntityId` 的回應沒有 `categoryId`）。

## 方式（假資料）

- 指令：主 tree 的 `tools/headless.sh` 加 `browse --fake <df4bcee1 的 tests/fixtures/browse>`。每次執行都設暫時的 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME`、`XDG_STATE_HOME`，加 `NFVIEW_UI_LAYOUT=1` 與 `OMNIPLAY_NO_AUDIO=1`。
- 操作：選設定檔，搜尋「連結測試電影」，開 90101 的詳細頁。連結的位置取自 `links_right=`、`links_about=` 行。
- (7) 用另 1 份 fixture：`config.json` 的 `fail` 加 `{op: person, from_s: 0, to_s: 999}`。

## 結果（假資料）

| 驗收項目 | 結果 | 判定 |
|---|---|---|
| (1) 游標 | 右欄 8 個連結（演員 7001～7003、類型 8001～8003、節目性質 8101、8102）逐一移上去：layout 都是 `:hover`，游標一直是 `cursor pointer`。捲到「關於」區塊，20 個連結（導演、編劇、13 位演員、3 個類型、2 個節目性質）逐一移上去，中間移到空白處：`cursor pointer` 20 次，每個連結都是 `:hover` | PASS |
| (2) 人物頁 | 點右欄第 1 位演員：`detail link kind=person id=7001`，0.5 秒後 `page=person open items=8`，和 `person-7001.json` 的 8 部相同。往下捲到底：`[fake] person` 只有 1 次，卡片數不變 | PASS |
| (3) 類型頁 | 點第 1 個類型：`kind=genre id=8001`，0.5 秒後 `page=genre open rows=3`。往下捲：`page=genre more ready rows=2 total=5`、`rows=1 total=6`，和假資料相同。點第 1 個節目性質：`kind=mood id=8101`，`page=genre open rows=2`，沒有 `page=genre more`（假資料沒有更多排） | PASS |
| (4) 返回 | 人物頁按 `Esc`：`page=details resume id=90101`，回到詳細頁。再按 `Esc`：`page=search back`，回到搜尋結果（開詳細頁的地方） | PASS |
| (5) 類型頁開詳細頁 | 類型頁按 `Enter`：`page=details open id=90111`。按 `Esc`：回到類型頁（截圖有類型名稱與 3 排）。再按 `Esc`：回到 90101 的詳細頁 | PASS |
| (6) 鍵盤到導演 | 按 `Tab` 11 次，第 11 次到「關於」區塊的導演（`details focus=link index=8`，頁面捲到看得到）。按 `Enter`：`details link kind=person index=8`、`detail link kind=person id=7101`、`page=person open items=2` | PASS |
| (7) 人物頁失敗 | `[fake] person failed (injected)`，1 行 `error page=person (catalog: network error (3 retries failed))`。留在詳細頁，沒有人名 | PASS |
| (8) review 項目 | 不是 qa 的項目 | 不適用 |
| log 不印名稱 | 所有假資料 log 都沒有人物頁的人名、類型頁的名稱 | PASS |

## Netflix 實測（(9)）

- 租約：lead 發放，2026-12-24 06:48～07:02，執行 3 次 `tools/nflease.py run`。不播放。log 寫檔前過濾。
- 影集《德魯納酒店》（81205849）與電影 83162991：從首頁「請繼續觀賞」開詳細頁。

| 項目 | 影集 81205849 | 電影 83162991 |
|---|---|---|
| 詳細頁的連結 | 右欄：3 位演員、4 個類型、7 個節目性質。「關於」：13 位演員、4 個類型、10 個節目性質。`detailmodal right cast=13 genres=4 moods=10 displayable=10` | 右欄：3 位演員、5 個類型、8 個電影性質。「關於」：3 位導演、1 位編劇、13 位演員、5 個類型、10 個電影性質 |
| 演員 | `kind=person id=30174875`，`page=person open items=5`（0.3 秒）。`Esc`：`page=details resume id=81205849` | `kind=person id=20003670`，`page=person open items=16`（0.3 秒）。`Esc` 回到詳細頁 |
| 導演 | 沒有導演 | 「關於」區塊的第 1 位導演：`kind=person id=20003671`，`page=person open items=9`。`Esc` 回到詳細頁 |
| 類型 | `kind=genre id=81427756`：`error page=genre (catalog: unexpected response: genre category: field categoryId)`，留在詳細頁 | `kind=genre id=1433679`：同一個錯誤，留在詳細頁 |
| 節目性質 | 沒有實測（類型的錯誤後，腳本的下一步點到首頁） | `kind=mood id=100046`：同一個錯誤，留在詳細頁 |
| manifest、license、預告 | 3 次執行的 log 都沒有 manifest、license 的行，也沒有 `playing` | 同左 |

- `GetGenreUnifiedEntityId` 的回應：GraphQL 沒有錯誤（`errors` 不是錯誤的來源），回應是 JSON，但 `data` 下面沒有字串的 `categoryId`。錯誤種類：kind 是 `genre` 與 `mood`，欄位是 `categoryId`（設計文件標 [不確定] 的推測項）。
- 實際的欄位名稱沒有記到：log 不印回應的鍵。建議錯誤時印 `data` 下的鍵路徑（只印鍵名，不印值），再實測 1 次。
- 類型頁失敗時，留在詳細頁。log 有 1 行，沒有類型名稱。這和 (6)、(7) 的規則相同。

## 其他

- 右欄的節目性質：網頁版右欄只顯示 1 個（REQ-UX-087）。omniplay 的右欄顯示 7 個（影集）、8 個（電影）。`displayable=10` 表示 10 個都可以顯示。是否和網頁版相同，請 lead 判斷。
- 詳細頁的 `Shift+Tab` 也往前移（`browse.rs` 的 `details_tab_next` 不看 `Shift`）。`ca73e98f` 已經是這樣，不是本任務造成。
- 從類型頁開的詳細頁按 `Esc` 回到類型頁時，log 寫的是 `page=home back top=0`。畫面是類型頁，只有 log 的名稱不對。
- Disney+：假資料的 Disney+ 片子沒有演員資料，沒有用畫面確認。單元測試 `links_right=-` 有涵蓋。
- 截圖只存在 qa 的暫存目錄，沒有進 repo。

## rc.2 重測（(9) 類型頁與節目性質頁）

- **執行檔：** `~/.local/bin/omniplay-rc`，`omniplay 0.1.0 (b87c9daa)`。內含 DEF-GENRE-CATEGORYID。
- **租約：** RC0180-RC2（Netflix），2026-12-24，執行 2 次 `tools/nflease.py run`，08:03 歸還。不播放。log 寫檔前過濾。
- **操作：** 從首頁「請繼續觀賞」開影集 81205849 的詳細頁。第 1 次點右欄第 1 個類型，第 2 次點右欄第 1 個節目性質。

| 核對項目 | 結果 | 判定 |
|---|---|---|
| 1. 類型頁開得起來，往下捲載入更多 | `detail link kind=genre id=81427756`。接著 `pinot errors: n=1 kinds=BAD_REQUEST paths=page`、`error page=genre (catalog: unexpected response: genre page: graphql error)`。留在詳細頁，沒有類型頁 | FAIL |
| 1. 節目性質頁開得起來 | `detail link kind=mood id=81347806`，同一個錯誤（`BAD_REQUEST`，`paths=page`）。留在詳細頁 | FAIL |
| 2. 沒有 `GetGenreUnifiedEntityId` | log 不印請求名稱，無法從 log 確認。錯誤已經不是 rc.1 的 `genre category: field categoryId`，表示這一步已經拿掉 [不確定] | 不能判定 |
| 3. `GetBrowsePage` 少 2 個變數時是否正常 | 不正常：GraphQL 回 1 個 `BAD_REQUEST` 錯誤，路徑是 `page`。原因推測是少了 `channelsCardV2Enabled`、`options`（網頁版有送，見 `docs/qa/NF-OBS-GENREID.md`），或 `categoryId` 的格式不對 [不確定] | FAIL |
| 4. 節目性質的個數 | 右欄 3 個（81347806、100050、100046），「關於」3 個（`about_lines=演員:13,類型:4,節目性質:3`）。`detailmodal right cast=13 genres=4 moods=10 displayable=3`。NF-OBS-GENREID 的記錄：影集 `isMood` 是 true 的有 3 個 | PASS |

- 2 次執行都沒有 manifest、license、`E123` 的行。
- 建議：錯誤時印 GraphQL 錯誤的 `message` 種類與 `extensions` 的鍵名（不印值），或先補上網頁版的 2 個變數再實測。

## rc.3 重測（(9) 類型頁與節目性質頁）

- **執行檔：** `~/.local/bin/omniplay-rc`，`omniplay 0.1.0 (b5411412)`。內含 DEF-GENRE-CATEGORYID-R2。
- **租約：** RC0180-RC3（Netflix），2026-12-24。用 rc.3 執行 3 次 `tools/nflease.py run`，09:22 歸還。不播放。log 寫檔前過濾。
- **操作：** 從首頁開影集 70136117 的詳細頁。第 1 次點右欄第 1 個類型，第 2 次點右欄的節目性質。開頁後用滾輪往下捲，再按 `Esc`。

| 核對項目 | 結果 | 判定 |
|---|---|---|
| 類型頁開得起來 | `detail link kind=genre id=34028`，接著 `genre page rows=7 more=yes`，`page=genre open rows=7`（點選後 2.2 秒） | PASS |
| 類型頁往下捲 | `page=genre more ready rows=2 total=9`，之後 `more=no` | PASS |
| 類型頁按 `Esc` | `page=details resume id=70136117` | PASS |
| 節目性質頁開得起來 | `detail link kind=mood id=108393`，接著 `genre page rows=6 more=yes`，`page=genre open rows=6`（點選後 2.1 秒） | PASS |
| 節目性質頁往下捲 | `page=genre more ready rows=6 total=12` | PASS |
| 節目性質頁按 `Esc` | `page=details resume id=70136117` | PASS |
| 沒有 GraphQL 錯誤 | 2 次執行都沒有 `pinot error` 的行 | PASS |
| 右欄的節目性質個數 | `detailmodal right cast=10 genres=3 moods=7 displayable=1`。右欄 1 個（108393），「關於」1 個（`節目性質:1`） | PASS |

- 3 次執行都沒有 manifest、license、`E123` 的行。
- 第 2 次執行沒有點中節目性質：首頁排序改變，開到別部片。第 3 次重做。
