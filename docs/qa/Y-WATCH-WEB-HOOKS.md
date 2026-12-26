# qa：Y-WATCH-WEB-HOOKS（#981，PR #999）

- 日期：2026-12-26
- 版本：main 63e9a586（release build）

## 1. 決定 222 播放檢查

| 模式 | 指令 | 結束碼 | 畫格 | 丟幀 |
|---|---|---|---|---|
| 已登入 | `yt-play aqz-KE-bpKQ 20` | 0 | 1125 | 20（1.75%） |
| 未登入 | `yt-play aqz-KE-bpKQ 20` | 0 | 1073 | 64（5.63%） |

- 這次和 build 同時跑，負載高。依規定，丟幀不作為判斷依據。
- 判定：通過。

## 2. 廣告中的觀看頁

- 方法：
  - `tools/headless.sh` 開已登入的 browse，搜尋 ykSHce1y3xQ，開觀看頁。真實畫面不截圖，只看 log（lead 決定，`wt/lead-build/lead-981-qa.md`）。
  - 開播前先往下捲動，讓留言載入，再捲回頂端，按 Enter 開播。
  - 已登入播放會改變帳號在這部影片的觀看位置。搜尋卡片沒有顯示觀看位置，所以播放前沒有記下。
- 2 次播放都有片頭廣告。片中的 113.566 s 與 204.500 s 都是 `verdict=play_on`。

第 2 次（開播前已載入留言）的 log：

| 時間點 | log |
|---|---|
| 開播前 | `shown=3 chapters=40 comments=ready listed=20 scroll=0/0` |
| 開播 | `play request start=0` |
| 廣告開始 | `youtube watch ad=true` |
| 廣告中 | 沒有新的 `layout youtube watch` 行 |
| 廣告結束 | `ad stage over via=ended`，接著 `youtube watch ad=false` |

- 廣告開始與結束時，觀看頁都有收到通知（`ad=true`、`ad=false`）。
- `shown=` 與 `listed=` 不能用來判斷廣告中的畫面：
  - 版面 log 的 `listed=` 是已載入的留言數（`c_list.len()`），`shown=` 是說明的收合行數（`desc_shown`）。
  - 廣告中只改畫出來的內容，這 2 個值不變。所以廣告中仍是 `listed=20`，log 也沒有印新的一行。
  - lead 的判斷條件「`ad=true` 時 `listed=0`」，用現在的 log 做不到。
- 「說明收成 3 行」「留言只剩標題列」「（廣告後開始）」「時間戳按了沒有作用」：這次都記「沒有確認」。
- lead 決定（`lead-980-qa.md` 的「補充」）：記「沒有確認」不算 FAIL。TD-WATCH-LAYOUT-LOG 會加 `desc_drawn=`、`comments_drawn=`、`title_ad=`、`stamps_active=`，合併後用這 4 個欄位補確認。
  - 開播前說明本來就是 3 行，沒有先展開。真實回應沒有「更多」的位置，所以不能先展開。

### 2.1 補確認（main 67202910，TD-WATCH-LAYOUT-LOG 合併後）

- 方法和上面相同。`NFVIEW_UI_LAYOUT=1`，已登入，ykSHce1y3xQ，開播前先捲動載入留言。
- 第 2 次播放有片頭廣告。log 的順序：

| 時間點 | log |
|---|---|
| 開播前 | `shown=3 comments=ready listed=20 desc_drawn=3 comments_drawn=20 ad_suffix=0 stamps_active=0` |
| 廣告開始（t=46.534） | `desc_drawn=3 chapters_drawn=0 comments_drawn=0 ad_suffix=1 stamps_active=0` |
| 廣告中 | 沒有 `item=more`、`item=sort#0`、`item=sort#1`、`item=comment-more#N` 的行 |
| （t=46.548） | `youtube watch ad=true` |
| 廣告結束（t=46.688） | `ad stage over via=ended` |
| 正片開始（t=48.626） | `desc_drawn=3 comments_drawn=20 ad_suffix=0 stamps_active=0`，`item=more`、`item=sort#N`、`item=comment-more#N` 的行又出現 |
| （t=48.687） | `youtube watch ad=false` |

- 廣告中的值是 3、0、1、0，和 pm 寫的預期相同：說明畫 3 行、留言只畫標題列、標題加「（廣告後開始）」、時間戳不作用。
- 廣告結束後，留言恢復成 20 則，`ad_suffix` 回到 0。
- 版面 log 比 `youtube watch ad=` 的 log 早約 0.06 s 印出。判定只看值，不看這 2 種 log 的先後。
- `stamps_active` 在廣告前也是 0：說明只顯示 3 行，這 3 行沒有時間戳。廣告前展開說明時的值，由第 3 項確認。
- 判定：第 2 項通過。

## 3. 播放中按時間戳跳過片中位置

- 等 TD-WATCH-LAYOUT-LOG 合併後實測（lead 決定）。
- 已知：ykSHce1y3xQ 的 `youtube watch reply chapters=40`，說明有時間戳。

## 待辦

- TD-WATCH-LAYOUT-LOG 合併後，補第 2 項（廣告中畫出的說明行數、留言、標題）與第 3 項。
