# APPLETV-OBS9 觀察紀錄（#1045）

- 日期：2026-12-27。
- 執行者：qa。
- 方式：用 `cred_browser.py open appletv --task APPLETV-OBS9` 開測試瀏覽器 9339。不加 `--play`，不領租約，不播放。
- 記錄的範圍：主機、路徑、參數名稱、`topResultsOnly` 的值、搜尋詞的字數、請求的次數與時間。
- 不記錄的內容：搜尋詞以外的參數值、cookie、token、header 的值、回應內容。不截圖。
- 結論：網頁版的 `uts/v3/search` 一律送 `topResultsOnly=true`。

## 1. 步驟

1. 開 `https://tv.apple.com/tw`，等 12 秒。
2. 點頁面上方的搜尋框。
3. 輸入 1 個詞。
4. 等 3 秒，按 Enter。
5. 等 10 秒。

我做了 2 次：

| 次 | 輸入方式 | 字數 |
|---|---|---|
| 第 1 次 | 1 次輸入 1 個字，間隔 0.4 秒 | 2 |
| 第 2 次 | 1 次輸入整個詞 | 2 |

## 2. 結果

### 2.1 第 1 次（逐字輸入）

| 時間（秒） | 階段 | 請求 | `topResultsOnly` | 搜尋詞字數 |
|---|---|---|---|---|
| 13.6 | 點搜尋框 | `GET /api/uts/v3/search/landing` | 沒有這個參數 | - |
| 14.3 | 輸入 | `GET /api/uts/v3/search/hints` | 沒有這個參數 | 1 |
| 14.3 | 輸入 | `GET /api/uts/v3/search` | `true` | 1 |
| 14.7 | 輸入 | `GET /api/uts/v3/search/hints` | 沒有這個參數 | 2 |
| 14.7 | 輸入 | `GET /api/uts/v3/search` | `true` | 2 |

### 2.2 第 2 次（整個詞）

| 時間（秒） | 階段 | 請求 | `topResultsOnly` | 搜尋詞字數 |
|---|---|---|---|---|
| 13.3 | 點搜尋框 | `GET /api/uts/v3/search/landing` | 沒有這個參數 | - |
| 13.9 | 輸入 | `GET /api/uts/v3/search/hints` | 沒有這個參數 | 2 |
| 13.9 | 輸入 | `GET /api/uts/v3/search` | `true` | 2 |

### 2.3 參數名稱

- `search`：`caller`、`locale`、`pfm`、`searchTerm`、`sf`、`topResultsOnly`、`utscf`、`utsk`、`v`。
- `search/hints`：`caller`、`locale`、`pfm`、`searchTerm`、`sf`、`utscf`、`v`。沒有 `utsk`。
- `search/landing`：`caller`、`locale`、`pfm`、`sf`、`utscf`、`utsk`、`v`。

### 2.4 次數

- 網頁版每次搜尋框的內容改變，就送 1 次 `search/hints` 和 1 次 `search`。2 個請求同時送出。
- 第 1 次輸入 2 次，`search/hints` 送了 2 次，`search` 送了 2 次。
- 第 2 次輸入 1 次，`search/hints` 送了 1 次，`search` 送了 1 次。
- 按 Enter 時，網頁版沒有再送請求。網址是 `/tw/search`，沒有查詢參數。
- 結果頁沒有「查看全部」之類的連結（0 個），所以沒有看到 `topResultsOnly` 是其他值的請求。

## 3. 給實作的資料

- `topResultsOnly` 的常數：`true`。
- 網頁版在輸入時就送 `search`，不等 Enter。
