# qa：DEF-YT-CHANNEL-TABS（#1021，PR #1025）

- 日期：2026-12-27
- 版本：main 79f130ef（release build，用 `git archive` 取出這個 commit 再 build）

## 1. 決定 222 播放檢查（驗收第 7 點）

| 模式 | 指令 | 結束碼 | 畫格 | 丟幀 | 影音資料 |
|---|---|---|---|---|---|
| 已登入 | `yt-play aqz-KE-bpKQ 20` | 0 | 1152 | 4（0.35%） | 24481034 bytes |
| 未登入 | `yt-play aqz-KE-bpKQ 20` | 0 | 1156 | 1（0.09%） | 24965034 bytes |

- 2 次都沒有 `request failed`。
- 判定：通過。

## 2. 一行試播

### 2.1 方法

- 指令：`tools/headless.sh ./omniplay browse`，用已登入的帳號，顯示 1920×1080，設 `NFVIEW_UI_LAYOUT=1`。
- 用 `NFVIEW_UI_SCRIPT` 開 YouTube 分頁，再開訂閱頁。按第 1 張卡片，在展開卡播放，再按展開卡的頻道名稱，開頻道頁。之後用 `Esc` 關閉展開卡。
- 在影片分頁按 `End` 捲到底，下一頁的請求送出後，馬上用鍵盤切到播放清單分頁，再切回影片分頁。之後再按 2 次 `End`。
- 跑 2 次。第 1 次切分頁的時間太早，請求還沒送出。第 2 次在請求送出後切分頁，結果見 2.2。

### 2.2 結果（第 2 次）

| 時間（s） | log | 說明 |
|---|---|---|
| 27.322 | `youtube request page=channel more=true` | 影片分頁的下一頁請求 |
| 27.371 | `youtube channel tab=1`，`request ... more=false` | 切到播放清單 |
| 27.488 | `youtube reply dropped page=channel` | 影片下一頁的舊回應丟掉 |
| 27.540 | `youtube channel tab=0`，`request ... more=true` | 切回影片，重送下一頁 |
| 27.572 | `youtube reply dropped page=channel` | 播放清單的舊回應丟掉 |
| 27.715 | `youtube reply page=channel more=true cards=30 next=true` | 下一頁到達 1 次 |

- 影片分頁的卡片數依序是 29、59、89、119。每批 30 張只加 1 次，沒有重複的批次。
- 沒有 `autoload` 行。這個頻道的分頁第 1 頁都有能顯示的項目，所以沒有觸發自動載入。
- 第 1 次的卡片數依序是 29、59、89。切分頁時沒有請求在途，播放清單 20 個。
- 2 次的結束碼都是 0。
- 帳號的觀看位置：`EFbqpeAgsME` 在展開卡播了約 5 秒。第 1 次播的影片也相同。

### 2.3 判定

- 一行試播：通過。切分頁時的舊回應都丟掉，沒有重複的批次。
