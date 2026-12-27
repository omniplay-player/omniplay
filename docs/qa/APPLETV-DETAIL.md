# APPLETV-DETAIL 驗收紀錄（#1044，PR #1110）

- 執行檔：main `fad28d76` 的 release build。
- 日期：2026-12-27。
- 執行者：qa。
- 方式：真實的 `browse`（已登入 Apple TV），經 `tools/headless.sh` 執行。開詳細頁，不按播放，不播加密分段。
- 網頁版對照：測試瀏覽器 9339，不加 `--play`，不領租約。只記季號、集數、長度與數量。
- 結論：第 2 項不通過，已交 triage。第 3 項沒有做，因為找不到有特別篇的劇。第 1 項的季數與電影通過，集數不同（原因同第 2 項）。第 4、5 項通過。第 6、7 項等 #1036 第 2 步。

## 1. 開過的詳細頁

我在合併模式的首頁移到最下面的排，再往上逐排開第 1 張卡片。每張開 5 秒，按 Esc 關閉。

| 片子 id（前 16 字元） | 種類 | log |
|---|---|---|
| `umc.cmc.1zzly0va` | 劇 | `show seasons=1 episodes=6/10 playable=6` |
| `umc.cmc.5tugaz9v` | 電影 | `movie playable=1 ctx_agid=1` |
| `umc.cmc.6wsi780s` | 劇 | `show seasons=5 episodes=6/50 playable=6` |
| `umc.cmc.5h5mr0sh` | 劇 | `show seasons=1 episodes=6/8 playable=6` |
| `umc.cmc.2yhce9h1` | 劇 | `show seasons=2 episodes=11/16 playable=11` |
| `umc.cmc.3t6dvnnr` | 電影 | `movie playable=1 ctx_agid=1` |
| `umc.cmc.62l8x0ix` | 劇 | `show seasons=2 episodes=6/20 playable=6` |
| `umc.cmc.3f1fb5wz` | 電影 | `movie playable=1 ctx_agid=1` |
| `umc.cmc.72legmwo` | 電影 | 5 秒內沒有 `movie playable=` 行 |
| `umc.cmc.4v3f5ood` | 劇 | `show seasons=1 episodes=4/4 playable=4` |

## 2. 第 1 項：REQ-ATV-041

### 2.1 劇

網頁版的劇頁把季與集放在 HTML 的 `serialized-server-data`。它的季清單有每季的 `episodeCount`，集的 shelf 有全部的集。

| 片子 | 程式的季數 | 網頁版的季數與每季集數 | 網頁版的集 shelf | 程式列出的集 |
|---|---|---|---|---|
| `umc.cmc.6wsi780s` | 5 | 1:10 2:10 3:10 4:10 5:10 | 50 | 6 |
| `umc.cmc.1zzly0va` | 1 | 1:10 | 10 | 6 |
| `umc.cmc.2yhce9h1` | 2 | 1:8 2:8 | 16 | 11 |
| `umc.cmc.62l8x0ix` | 2 | 1:10 2:10 | 20 | 6 |

- 季數：4 部都和網頁版相同。
- 集數：4 部都比網頁版少。原因見第 3 節。
- 集名：log 沒有集名的文字，我也沒有截真實服務的畫面。所以這次沒有比對集名。

### 2.2 電影

- 3 部電影的 `layout details` 行都有 `hero_title=text` 與 `buttons=play`。片名與播放鍵都有。
- `umc.cmc.72legmwo` 也有 `hero_title=text` 與 `buttons=play`。但是 5 秒內沒有 `[appletv] movie playable=` 行，`about=-`。

## 3. 第 2 項：每季的列出數與總數（不通過）

- 6 部劇中有 5 部的列出數比總數少：6/10、6/50、6/8、11/16、6/20。只有 4/4 相同。
- 第 1 季的頁面：
  - `umc.cmc.6wsi780s`：`page=episodes ready season=1 count=6`，網頁版是 10 集。
  - `umc.cmc.2yhce9h1`：`season=1 count=5`，網頁版是 8 集。
- [推論] 程式的 `shows/<id>/episodes` 回應有分頁，程式只讀了第 1 頁。
- lead 的規則是「列出數小於總數時交 triage 開缺陷」。我已交 triage。

## 4. 第 3 項：特別篇（沒有做）

- 第 2.1 節的 4 部劇，網頁版的季號都從 1 開始。沒有第 0 季，也沒有缺少季號的季。
- 首頁的其他排沒有逐張查。要 1 部已知有特別篇的劇才能做這項。

## 5. 第 4 項：背景更新後首頁只載入 1 次

- 2 次執行的 log 都只有 1 行 Apple TV 的 `page=home ready`（`rows=10 min_items=3`）。
- 2 次執行都沒有 `login reload`、`[relogin]` 的行。所以這 2 次沒有發生背景更新。背景更新的情況沒有實測到，只有 CI 的測試。

## 6. 第 5 項：log 的內容

- `[appletv]` 的 log 行只有 `web token ok=1`、`home region=tw`、`home login=1 rows=10`、`show ...`、`movie ...`。
- 沒有 cookie、token 的值，也沒有網址的查詢值。

## 7. 等 #1036 第 2 步的項目

- 第 6 項：按 1 集播放時，播的是按下的那 1 集。
- 第 7 項：驗收 0a 的 `[appletv] license released`。
- 這次沒有按播放。`play pick` 行記錄播放鍵指向哪 1 集，例如 `play pick season=1 episode=4`。這行不是播放。

## 8. 補充（2026-12-27）：第 3 項再找特別篇，第 6、7 項

執行檔：main `100c6354` 的 release build。已登入的選片畫面，`tools/headless.sh`，沒有播放，沒有租約。

找法：

- 搜尋 10 個詞。搜尋結果切到 Apple TV，開第 1 個結果的詳細頁。
- 季號看 omniplay 的 log：`seasons count=`，以及 `season index=0 number=`（第 1 季的季號）。
- 片名用測試瀏覽器（9339）開網頁版的劇頁，讀頁面標題。

| 搜尋詞 | 第 1 個結果 | log |
|---|---|---|
| Mythic Quest | 神話任務（劇） | `seasons=4 episodes=40/40`，第 1 季的季號 1，第 1 季 11 集 |
| Doctor Who | 時光大盜（劇） | `seasons=1 episodes=10/10`，季號 1 |
| Sherlock | 黑鳥（劇） | `seasons=1 episodes=6/6`，季號 1 |
| Downton Abbey | 電影，不是劇 | 沒有季 |
| Friends | 掩耳盜鄰（劇） | `seasons=2 episodes=19/19`，季號 1，第 1 季 9 集 |
| The Office | 片廠風雲（劇） | `seasons=1 episodes=10/10`，季號 1 |
| 特別篇 | Apple TV 沒有結果 | 沒有開詳細頁 |
| Carpool Karaoke | Carpool Karaoke 兜風 KTV（劇） | `seasons=1 episodes=22/22`，只有第 5 季，22 集 |
| Snoopy | 電影，不是劇 | 沒有季 |
| Fraggle Rock | Fraggle Rock（劇） | `seasons=4 episodes=96/96`，季號 1，第 1 季 24 集 |

結果：

- 8 部劇都沒有第 0 季。所以第 3 項還是沒有做，請 pm 照先前的決定用 `cargo test` 判定。
- 神話任務的 2 集特別篇，網頁版本身就放在第 1 季。網頁版的季與集數是 `1:11 2:9 3:10 4:10`。omniplay 的第 1 季也是 11 集，和網頁版相同。
- 程式碼的觀察：`src/appletv_catalog.rs` 的集沒有 `seasonNumber` 時，歸到第 1 季（`unwrap_or(1)`）。這 8 部的集都有季號，所以沒有遇到這種情況。

第 6、7 項：

- 已在 Apple TV 租約下實測，2 項都通過。
- 結果在 `docs/qa/DEF-MP4-MULTI-TRACK.md` 第 4 節。
