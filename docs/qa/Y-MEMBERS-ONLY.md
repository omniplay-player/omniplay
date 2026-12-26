# qa：Y-MEMBERS-ONLY

- Issue：#1070（PR #1074）
- 合併 commit：`7fede2ec`
- 執行檔：main `7fede2ec`，用 `git archive` 取出後 build release。
- 日期：2026-12-28
- 判定：PASS（pm 的 2 項與決定 222）。頻道頁見第 4 節。
- 帳號：YouTube 已登入，不是測試片頻道的會員。log 寫檔前過濾查詢參數與長字串。沒有截圖。

## 1. 決定 222

`yt-play aqz-KE-bpKQ 20`：

| 次 | 結束碼 | 畫面 | 掉幀 |
|---|---|---|---|
| 登入 | 0 | 1139 | 2 |
| 匿名 | 0 | 1140 | 12 |

- 判定：PASS。登入播放會改這部片的觀看位置。

## 2. 第 1 項：會員專屬影片的 `yt-play`（REQ-YT-194 (b)）

- 指令：`yt-play Drblz9QAZYY 20`，已登入（`docs/qa/Y-MEMBERS-OBS.md` 的片）。
- 結果：
  - `player response len=6153 loggedOut=false`。
  - 之後印「這是頻道會員專屬的影片，加入會員後才能看。」。
  - 結束碼 1。
- 沒有下載影音資料，沒有重試。
- 判定：PASS。

## 3. 第 2 項：已登入首頁的會員卡片（REQ-YT-190、192）

- 執行：真實的 `browse`，1920×1080，`NFVIEW_UI_LAYOUT=1`。第 8 s 點 YouTube，第 20 s 滾輪往下 100 格。
- 第 1 次執行時，第 4 s 點 YouTube 時導覽列還在變，沒有點到。第 2 次改在第 8 s 點。

| 時間（browse 內） | log |
|---|---|
| 8.043 s | `youtube request page=home more=false` |
| — | `[youtube] catalog skipped live=0 shorts=18 members=12` |
| 8.949 s | `youtube reply page=home cards=32 next=true` |
| — | `layout youtube page=home items=20 cols=2 …` |
| 20.927 s | 下一頁 `cards=21`，`members` 沒有出現（0） |
| 21.861 s | 再下一頁 `cards=22`，`skipped live=1 shorts=0 members=0` |

- 第 1 頁：回應有 32 張卡片，其中會員專屬 12 張。版面只有 20 張（32 減 12），預設「隱藏」時這 12 張不在畫面上。
- 12 張和 Y-MEMBERS-OBS 第 2 節網頁版首頁的 12 張相同數量。
- 判定：PASS。

## 4. 頻道頁（review 的提醒）

- 用 `tools/cred_browser.py` 開 9337（已登入，無頭）。在測試片頻道的 2 個分頁，只數 `ytInitialData` 的卡片與徽章。沒有播放。

| 分頁 | `lockupViewModel` | 有 `BADGE_MEMBERS_ONLY` |
|---|---|---|
| 首頁（Home） | 60 | 0 |
| 影片（Videos） | 30 | 4 |

- 已登入時，頻道「首頁」分頁的「Members-only videos」區塊沒有徽章。未登入時這個分頁有 12 張帶徽章（Y-MEMBERS-OBS 第 2 節）。
- **[推論]** omniplay 的頻道頁：程式會認出「影片」分頁的會員專屬卡片，並隱藏它們。已登入時「首頁」分頁的會員專屬卡片沒有徽章，會照常顯示，按下後 `yt-play` 回會員專屬的訊息。
- qa 沒有用 omniplay 實際開這個頻道頁。
- 9337 用完已 `close 9337`。
