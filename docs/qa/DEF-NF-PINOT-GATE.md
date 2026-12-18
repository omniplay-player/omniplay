# qa 報告：DEF-NF-PINOT-GATE（Netflix 帳號實測）與 NF-OBS-NEXT 第 33 項

- **Issue：** #362（PR #363）
- **合併 commit：** `3d10356f`。執行檔：用 `git archive` 取出後 build，31273856 bytes，和 platform 的報告相同。sha256 開頭 `a40923b0a6cc99b0`。
- **日期：** 2026-12-18 20:17～20:19
- **租約：** `DEF-NF-PINOT-GATE`（lead 發，到 20:37）。`omniplay` 的指令都在同 1 次 `tools/nflease.py run` 內執行。omniplay 沒有播放。20:19 歸還。
- **網頁版：** lead 開的測試瀏覽器（CDP `127.0.0.1:9336`，無頭）。用 `Page.navigate` 開 `/browse` 2 次（20:17:48、20:18:54），讀完回到 `about:blank`。2 次都出現設定檔選擇畫面，沒有點。
- **同時播放：** 使用者在 `w1A:pBV` 播 Disney+（log 是 HLS 的分段）。Netflix 的項目照常做（停止條件只在使用者播 Netflix 時）。
- **記錄：** 只記結構。原始 HTML 沒有存檔，也沒有印到 pane。

## 結果

- 種類是 `cache outside reactContext`。快取在 HTML 中另 1 段指派，lead 的判斷 (A) 成立。
- `catalog home` 與 `browse` 的 log 相同：

```
[catalog] pinot start page: cache outside reactContext; reading /browse again
[catalog] pinot cache: ROOT_QUERY outside, pinotBrowsePage outside, script netflix.reactContext.models.graphql
[catalog] pinot failed: cache outside reactContext; using loco
```

| 指令 | 結果 |
|---|---|
| `omniplay catalog home 10 1` | 結束碼 0。`generation 1, 10 rows`。10 排的 `context` 依序是 `popularTitles`、`continueWatching`、`genre`、`genre`、`similars`、`similars`、`watchAgain`、`similars`、`genre`、`newThisWeek`（`loco` 的排） |
| `omniplay browse`（不播放） | 結束碼 0。`section=netflix ready rows=20`。「我的清單」頁 `service=netflix rows=1`。`quit via=Q` |
| license | omniplay 沒有播放。2 個 log 的 `license`、`E123`、`Quota`、`LEASE` 都是 0 行 |

- `browse` 也讀了 Disney+ 的首頁與「我的清單」（`services netflix,disney`），這是 `browse` 原本的行為，沒有播放。

## NF-OBS-NEXT 第 33 項：原始 HTML 中快取的位置

- 方式：CDP `Network.getResponseBody` 讀 `/browse` 文件的原始 HTML，在記憶體中只算結構。
- 字串值換成 `…`，數字換成 `#`。

| 項目 | 第 1 次（20:17:48） | 第 2 次（20:18:54） |
|---|---|---|
| HTML 長度 | 817696 | 823742 |
| `<script>` 的數目 | 11 | 11 |
| `netflix.reactContext =` 所在的 `<script>` | 第 4 個（從 0 算） | 第 4 個 |
| `ROOT_QUERY` 所在的 `<script>` | 第 5 個 | 第 5 個 |
| `ROOT_QUERY` 在整份 HTML 出現的次數 | — | 1 |
| `pinotBrowsePage` 在整份 HTML 出現的次數 | — | 1 |

- 第 1 次沒有算整份 HTML 的次數。lead 的回覆要求另記次數，所以 20:18:54 再開 1 次，只讀 HTML。

包含 `ROOT_QUERY` 的 `<script>`（第 5 個）：

| 項目 | 值 |
|---|---|
| 標籤 | `<script>`（沒有屬性） |
| 長度 | 419526 |
| 開頭 80 字元 | `netflix.reactContext.models.graphql = JSON.parse(…);` |
| 指派的名稱 | 只有 `netflix.reactContext.models.graphql` |
| `ROOT_QUERY` 的位置 | 第 263 個字元 |
| `pinotBrowsePage` 的位置 | 第 2012 個字元 |
| 字面的 `"graphql"` 或 `\x22graphql\x22` | 都沒有 |

`netflix.reactContext =` 的 `<script>`（第 4 個）：

| 項目 | 值 |
|---|---|
| 長度 | 334779 |
| 開頭 80 字元 | `window.netflix = window.netflix || {}; netflix.reactContext = {…:…,…:{},…:{…:{…:` |
| 有沒有 `ROOT_QUERY` | 沒有 |

## 結論

- Pinot 的快取在第 4 個 `<script>` 之後的另 1 個 `<script>` 中。寫法是 `netflix.reactContext.models.graphql = JSON.parse(…);`。
- 這段的值是 1 個 JSON 字串，`JSON.parse` 之後才是物件。
- omniplay 只解析 `netflix.reactContext = …;` 那一段，所以 `models/graphql/data` 不存在。
- 選擇畫面的 HTML 也是這個結構。所以修正時不需要選設定檔。
- omniplay 的診斷行（`script netflix.reactContext.models.graphql`）和網頁版的 HTML 一致。所以 omniplay 拿到的 HTML 也有這段，判斷 (B)「omniplay 的 HTML 沒有快取」不成立。

## 原始資料

- qa scratchpad 的 `nfa/web_html.mjs`、`pg/run.sh`、`pg/h.json`、`pg/h2.json`、`pg/o1.txt`、`pg/o1.err`、`pg/b.log`（本機，沒有 commit）。
