# Y-MEMBERS-SHELF 驗收（issue #1083，PR #1086）

- 版本：main `b3b48c4b`，release 建置。
- 驗收方式照 issue #1083 最後的 pm 留言：驗 `UUMO…` 播放清單頁。omniplay 沒有入口時，報告寫「沒有入口」，以 CI 的單一測試判定。
- 測試頻道與 Y-MEMBERS-OBS 相同，帳號已登入，不是會員。
- 記錄只有數量與 id 的字首，沒有頻道名稱、清單名稱與其他 id。

## 結果

| 項 | 結果 | 判定 |
|---|---|---|
| `UUMO…` 播放清單頁 | 沒有入口 | 以 CI 判定（REQ-YT-190 驗收 (5)～(8)） |
| 決定 222 | 登入與匿名都是結束碼 0，有畫面 | PASS |

## 1. 找入口

omniplay 開播放清單頁的地方只有 2 個：頻道頁的「播放清單」分頁，以及自己的播放清單頁（`FEplaylist_aggregation`）。搜尋結果與首頁不顯示播放清單卡片。

| 路線 | 方法 | 結果 |
|---|---|---|
| 搜尋 | 已登入的 `browse`，在 YouTube 頁搜尋 `UUMO` 加頻道 id | `youtube reply page=search cards=15`。回應沒有播放清單的卡片，`catalog skipped lockup kinds` 沒有出現 |
| 頻道的「播放清單」分頁 | 用 9337（已登入）讀網頁版這個分頁的 `ytInitialData` | 14 個 `lockupViewModel`。`playlistId`、`contentId`、`browseId` 共 107 個值，以 `UUMO` 或 `VLUUMO` 開頭的是 0 個 |
| 頻道的「首頁」分頁（對照） | 同上 | 5 個 `shelfRenderer`。以 `UUMO` 開頭的值 1 個，以 `VLUUMO` 開頭的值 2 個。omniplay 不顯示這個分頁 |

- omniplay 的頻道頁用網頁版的「播放清單」分頁。這個分頁沒有會員專屬影片清單，所以 omniplay 進不去 `UUMO…` 清單頁。
- 會員專屬影片清單只連在頻道「首頁」分頁的區塊（Y-MEMBERS-OBS2）。pm 已決定不驗這個分頁。
- 自己的播放清單頁是帳號資料，這次沒有讀。
- 9337 由 qa 用 `tools/cred_browser.py` 開啟，讀完已關閉。

結論：沒有入口。這個任務以 CI 的單一測試判定（`members_only_by_the_shelf_link`、`members_only_by_the_playlist_id`）。

## 2. 決定 222

`yt-play aqz-KE-bpKQ 20`：

| 模式 | 結束碼 | 畫面 | 媒體位元組 |
|---|---|---|---|
| 登入 | 0 | `shown=1142 dropped=1` | 19574637 |
| 匿名 | 0 | `shown=1156 dropped=0` | 19574637 |

2 次都沒有 `request failed`。

## 3. 首頁的 log

已登入首頁的 log 是 `catalog skipped live=0 shorts=18 members=12`。數量和 Y-MEMBERS-ONLY 驗收時相同。
