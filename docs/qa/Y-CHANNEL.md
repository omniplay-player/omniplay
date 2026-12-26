# qa：Y-CHANNEL（#1011，PR #1019）

- 日期：2026-12-27
- 版本：main 57e1a5ca（release build，用 `git archive` 取出這個 commit 再 build）

## 1. 決定 222 播放檢查（驗收第 10 點）

| 模式 | 指令 | 結束碼 | 畫格 | 丟幀 | 影音資料 |
|---|---|---|---|---|---|
| 已登入 | `yt-play aqz-KE-bpKQ 20` | 0 | 1146 | 5（0.43%） | 24481034 bytes |
| 未登入 | `yt-play aqz-KE-bpKQ 20` | 0 | 1153 | 0 | 24481034 bytes |

- 2 次都沒有 `request failed`。
- 判定：通過。

## 2. 登入帳號的「已訂閱」與卡片的頻道 id（review 請 qa 看）

### 2.1 方法

- 欄位：lead 開的 9337（YouTube，已登入，無頭）。用 CDP 開首頁與訂閱頁，只讀 `ytInitialData`。另外從訂閱頁按 1 個頻道連結，讀頻道頁的 `browse` 回應。只記欄位路徑、數量與 true 或 false。沒有記頻道名稱與頻道 id。沒有播放，沒有截圖。讀完已歸還 9337。
- 實測：main 的 omniplay `browse`，用已登入的帳號，經 `tools/headless.sh` 執行（1920×1080）。按卡片在展開卡播放，再按展開卡的頻道名稱，看 log 的 `[youtube] channel ... subscribed=`。

### 2.2 卡片的頻道 id（9337 的欄位）

程式讀 2 個位置：頭像連結（`decoratedAvatarViewModel.rendererContext.commandContext.onTap.innertubeCommand.browseEndpoint.browseId`），沒有時讀名稱連結（`metadataRows[0].metadataParts[0].text.commandRuns[].onTap.innertubeCommand`）。

| 頁 | 卡片 | 數量 | 頭像連結 | 名稱連結 |
|---|---|---|---|---|
| 首頁 | 影片 | 35 | 有 | 有 |
| 首頁 | 影片 | 1 | 沒有 | 沒有 |
| 首頁 | 播放清單 | 1 | 沒有 | 沒有 |
| 首頁 | 廣告 | 4 | 沒有 | 沒有 |
| 訂閱 | 影片 | 51 | 有 | 有 |
| 訂閱 | 影片 | 59 | 沒有 | 有 |

- 首頁的影片卡片 36 張，35 張有頻道 id，來自 24 個頻道。
- 訂閱頁的影片卡片 110 張都有頻道 id，來自 56 個頻道。其中 59 張只有名稱連結，程式的第 2 個位置讀得到。
- Shorts 卡片（`shortsLockupViewModel`）不算在表內：首頁 18 個，訂閱頁 12 個。
- 判定：頻道 id 不是固定缺少。

### 2.3 「已訂閱」的欄位（9337）

- 從訂閱頁按頻道連結時，頻道頁的 `browse` 回應有 `frameworkUpdates.entityBatchUpdate.mutations`，共 2 個。種類是 `subscriptionStateEntity` 與 `subscriptionNotificationStateEntity`。
- `subscriptionStateEntity` 的欄位是 `key` 與 `subscribed`。它的 `key` 等於標頭 `subscribeButtonViewModel.stateEntityStoreKey`，`subscribed` 是 true。程式的讀法正確。
- 直接開頻道網址時，頁面的 `ytInitialData` 沒有 `frameworkUpdates`，已訂閱與未訂閱的頻道都一樣。omniplay 讀的是 `browse` 回應，不受影響。
- 按鈕裡的 `subscribeButtonContent.subscribeState.subscribed` 是 false，`unsubscribeButtonContent.subscribeState.subscribed` 是 true。2 種狀態都在，和程式的說明相同，不能用來判斷。

### 2.4 omniplay 實測

| 次 | 入口 | 卡片的影片 id | 結果 |
|---|---|---|---|
| r1 | 訂閱頁第 1 張 → 展開卡的頻道名稱 | `s9p2dSsuybI` | `channel open via=overlay`，`subscribed=true`，影片 30 部 |
| r5 | 首頁第 2 張 → 展開卡的頻道名稱 | `t_Efv3Mbv_U` | `channel open via=overlay`，`subscribed=true`，影片 30 部 |
| r3 | 搜尋結果第 1 張 → 展開卡的頻道名稱 | `CcLosiGwavs` | `channel open via=overlay`，`subscribed=false`，影片 30 部 |
| r2 | 首頁第 1 張 → 展開卡的頻道名稱 | `i_nBsxkABw4` | 沒有開頻道頁，影片繼續播放 |

- 3 次的 log 都是 `channel tabs=[videos,playlists] facts=2`。
- r2 按同一個位置沒有反應，r1、r3、r5 都有。可能是這張卡片沒有頻道 id（9337 的首頁也有 1 張影片卡片沒有），沒有確認。沒有頻道 id 時名稱不是連結，這是設計的行為。
- 所有次的結束碼都是 0。
- 帳號的觀看位置：上表 4 部影片各在展開卡播了約 5～10 秒。另外 r4 也播了 `QZtd-FrS-uU`。

### 2.5 判定

- 「已訂閱」：通過。訂閱頁的頻道是 true。搜尋結果的頻道是 false，這個頻道有沒有訂閱沒有另外查。
- 首頁與訂閱頁卡片的頻道 id：通過。沒有固定缺少，不用通知 lead。
