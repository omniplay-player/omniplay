# DEF-YT-PLAYLISTS-LOCKUP（#920）驗收

- 日期：2026-12-26
- 執行檔：main `27a9dcd4` 的 release build（#922 合併後）
- 帳號：真實的 YouTube 登入資料（browse 用 cookie）。
- 驗收 1～5 由 CI 與審查確認。qa 做驗收 6、7 與決定 222 的播放檢查。

## 決定 222 播放檢查：PASS

`aqz-KE-bpKQ` 播 20 秒：

| 帳號 | 結束碼 | frames | media bytes | part 46 |
|---|---|---|---|---|
| 登入 | 0 | `shown=1140 dropped=5 (0.44%)` | 24481034 | 0 |
| 未登入 | 0 | `shown=1122 dropped=33 (2.86%)` | 24481034 | 0 |

## 驗收 6：PASS

做法：開 browse，點 YouTube 分頁，再點側欄的「播放清單」。3 次的結果相同：

- `reply renderers=[...lockupViewModel:19]`
- `youtube playlists skipped kinds=[LOCKUP_CONTENT_TYPE_COURSE:1,RD:3,YS:1]`
- `youtube reply page=playlists playlists=14`
- `layout youtube page=playlists items=14`
- log 沒有 `playlists dropped n=` 行。

網頁版（9337，lead 核發，只讀）的 `/feed/playlists` 同一時間有 19 個 `lockupViewModel`：

- `contentType` 是 `PLAYLIST` 的 18 個，`COURSE` 的 1 個。
- `PLAYLIST` 之中，`RD` 3 個、`YS` 1 個。
- 預期的清單數：18 − 3 − 1 = 14，和 omniplay 相同。

## 驗收 7（#897 驗收 6）：PASS

網頁版 19 個項目的順序（只記 id 字首與種類）：

`LL`、`YS`、`PL`、`PL`、`PL`、`PL`、`WL`、`RD`、`FL`、`RD`、`PL`、`PL`、`PL`、`RD`、`PL`、`PL`、`PL`、`PL`（課程）、`PL`

去掉 `YS`、`RD` 與課程後，omniplay 的第 2 張卡片是第 1 個 `PL` 清單。

做法：

1. 在「播放清單」頁按 arrowright，焦點移到第 2 張卡片，按 Enter。
   - `youtube playlist open`，`youtube reply page=playlist cards=100 next=true`。
2. 按 Enter 開第 1 部影片的觀看頁：`youtube open video=DQDIY-ugfUk`。
3. 按 Enter 播放：`playing id=DQDIY-ugfUk`。
4. 播約 10 秒後按 `End`，跳到結尾。

結果：

- `back via=ended`，`frames: shown=280 dropped=0 (0.00%)`。
- `play end id=DQDIY-ugfUk via=ended no license`
- `youtube playlist autoplay`
- `youtube playlist next video=Z447FWl5fU4 index=1`
- `playing id=Z447FWl5fU4`，播約 11 秒，`frames: shown=306 dropped=5 (1.61%)`。
- 按 Q 離開播放器，回到觀看頁。之後回到 browse，`quit via=Q youtube`，結束碼 0。

第 1 部影片沒有從頭播到尾，用 `End` 跳到結尾。結尾之後的流程和自然播完相同（`via=ended`）。

## 記錄規則

網頁版只讀 `ytInitialData` 的 `contentId` 前 2 字與 `contentType`。沒有點選，沒有播放，沒有截圖。9337 用完已歸還 lead。
