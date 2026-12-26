# APPLETV-OBS10 觀察紀錄（集的分頁，DEF-ATV-EPISODES-PAGE）

- 日期：2026-12-27。
- 執行者：qa。
- 方式：用 `cred_browser.py open appletv --task APPLETV-OBS10` 開測試瀏覽器 9339。不加 `--play`，不領租約，不播放。
- 劇：`umc.cmc.6wsi780s`（5 季，每季 10 集，共 50 集）。
- 記錄的範圍：路徑、參數名稱、值的形式、`data` 的 key 名稱、數量。旗標與 `數字:數字` 形式的值記原文。其他值只記字數。
- 不記錄的內容：cookie、token、header 的值、片名、集名、回應內容。不截圖。
- 我做了 2 次，2 次的結果相同。下面是第 2 次的數字。
- 結論：網頁版用 `nextToken=<起點>:<數量>` 讀下一頁，每頁 10 集。回應裡沒有和 `nextToken` 相同的值。

## 1. 步驟

1. 開 `https://tv.apple.com/tw`，等 12 秒。
2. 往下捲動首頁，找到這部劇的卡片，點卡片。網頁版在頁內換到劇頁。
3. 等 10 秒。
4. 往下捲動劇頁 4 次。
5. 在集的 shelf 上往右捲動 12 次，每次間隔 1.2 秒。

## 2. 請求

| 時間（秒） | 時機 | 請求 | 其他參數的值 | `data.episodes` | 季號（集數） | 和前面重複的集 |
|---|---|---|---|---|---|---|
| 15.2 | 點卡片 | `shows/<id>/episodes` | `includeSeasonSummary=true`，`ctx_agid` 8 字，`ctx_brand` 12 字 | 6 | 1（6） | - |
| 15.2 | 點卡片 | `shows/<id>` | 沒有記 | - | - | - |
| 31.8 | 捲動集 | `shows/<id>/episodes` | `nextToken=0:10` | 10 | 1（10） | 6 |
| 33.0 | 捲動集 | `shows/<id>/episodes` | `nextToken=10:10` | 10 | 2（10） | 0 |
| 34.1 | 捲動集 | `shows/<id>/episodes` | `nextToken=20:10` | 10 | 3（10） | 0 |
| 38.1 | 捲動集 | `shows/<id>/episodes` | `nextToken=30:10` | 10 | 4（10） | 0 |
| 39.2 | 捲動集 | `shows/<id>/episodes` | `nextToken=40:10` | 10 | 5（10） | 0 |

- 主機都是 `tv.apple.com`，路徑都在 `/api/uts/v3/` 下。
- 6 個 `episodes` 回應合起來，不重複的集是 50 集，和總數相同。
- 頁面上的集連結：捲動前 6 個，捲動後 50 個。
- 劇頁沒有找到選第 2 季的按鈕。網頁版把 5 季的集放在同 1 個 shelf。

## 3. 第 5 節的 5 項

### 3.1 查詢參數的名稱

- 第 1 次（點卡片）：`caller`、`ctx_agid`、`ctx_brand`、`includeSeasonSummary`、`locale`、`pfm`、`sf`、`utscf`、`utsk`、`v`。
- 第 2 次以後（捲動）：`caller`、`includeSeasonSummary`、`locale`、`nextToken`、`pfm`、`selectedSeasonEpisodesOnly`、`sf`、`utscf`、`utsk`、`v`。

### 3.2 回應 `data` 的 key 名稱

- 第 1 次：`channels`、`episodes`、`episodesContentPersonalizedInfo`、`episodesPlayables`、`playables`、`seasonSummaries`、`selectedEpisodeIndex`、`totalEpisodeCount`。
- 第 2 次以後：`channels`、`episodes`、`episodesContentPersonalizedInfo`、`episodesPlayables`、`playables`、`totalEpisodeCount`。沒有 `seasonSummaries` 與 `selectedEpisodeIndex`。
- 數值：
  - 第 1 次的 `selectedEpisodeIndex` 是 0。
  - 每次的 `totalEpisodeCount` 都是 50。
  - 第 1 次的 `seasonSummaries` 是 1:10 2:10 3:10 4:10 5:10，每組是季號與 `episodeCount`。

### 3.3 每次的 `data.episodes` 數量

- 第 1 次：6。
- 第 2～6 次：每次 10。

### 3.4 第 2 次以後的請求

- 網頁版送了 5 次，都在捲動集的 shelf 時送出。
- 和第 1 次比，多了 2 個參數，也少了 2 個：
  - 多了 `nextToken`，值的形式是 `數字:數字`：`0:10`、`10:10`、`20:10`、`30:10`、`40:10`。
  - 多了 `selectedSeasonEpisodesOnly`，值是 `false`。
  - `includeSeasonSummary` 的值從 `true` 改成 `false`。
  - 少了 `ctx_agid` 與 `ctx_brand`。
- [推論] `nextToken` 的格式是 `<起點>:<數量>`，起點從 0 開始，每頁 10 集。`0:10` 從頭讀，所以和第 1 次的 6 集重複。

### 3.5 回應裡和 `nextToken` 相同的欄位

- 第 1 個回應：我搜尋了所有 `數字:數字` 形式的字串值，沒有找到。
- 第 2～6 個回應：我的腳本只留前 20 筆搜尋結果，20 筆都是下面的 `inUpNext` 類欄位。所以這 5 個回應沒有完整搜尋。
- 回應的 key 名稱也沒有 `next` 或 `token`。名稱含 `Next` 的只有 `inUpNext`、`isAddToUpNextEnabled`，型別都是布林值。
- [推論] 網頁版自己算 `nextToken`。它可能用已讀的集數與 `totalEpisodeCount` 來算。
