# UX-MEMBERS-DIM 驗收（issue #1081，PR #1087）

- 版本：main `0dd00f3c`，release 建置。
- 執行方式：`tools/headless.sh` 加 `browse --fake`。每次用暫時的 HOME、XDG_CONFIG_HOME、XDG_DATA_HOME、XDG_CACHE_HOME。
- 視窗 1280×720，`NFVIEW_UI_LAYOUT=1`，操作用 `NFVIEW_UI_SCRIPT`。
- 設定「變暗顯示」的執行，把 `{"yt_members_only":"dim"}` 寫進 `$XDG_CONFIG_HOME/omniplay/fake/settings.json`。
- 截圖只用來看畫面，不放進 repo。

## 結果

| 項 | 結果 | 判定 |
|---|---|---|
| 1. 設定切換 | 見第 1 節 | PASS |
| 2. 變暗與標示 | 見第 2 節 | PASS |
| 3. 點選與 `Enter` 只顯示提示 | 見第 3 節 | PASS |
| 4. 下一部跳過 | `Shift+N` 跳過。推薦影片沒有自動接續，見第 4 節 | PASS（`Shift+N`） |
| 5. 頻道名稱 | 見第 5 節 | PASS |
| 6. 194 (a) | 沒有觸發的方法，見第 6 節 | 以 CI 的單一測試判定 |
| 決定 222 | 見第 7 節 | PASS |

## 1. 設定切換（REQ-YT-191 (3)）

預設是「隱藏」。操作順序：

1. 開 YouTube 頁。log 是 `layout youtube page=home items=12`。
2. 點「設定檔」，按 `S`，開啟設定畫面。
3. 按 `↓`，再按 `→`，選「變暗顯示」。
4. 按 `Enter`。

設定畫面有「會員專屬影片」，選項是「隱藏（使用中）」與「變暗顯示」。說明文字是「YouTube 頻道會員專屬的影片。隱藏：不顯示。變暗顯示：顯示，但不能播放。」

按 `Enter`（t=14.000）後的 log：

```
[ui] members-only=dim source=switch
[ui] layout youtube page=home items=13 cols=2 card=209x118 focus=0 scroll=0 chips=20 chip=0
```

- 同一個畫面更新就多 1 張卡片（12 到 13），在 1 秒內。
- 之後到 t=16 都沒有 `youtube request`，只有 1 張縮圖的載入（`posters loading visible=16 loading=1`）。

## 2. 變暗與標示（REQ-YT-193 (1)）

首頁第 3 張（`vid-m01`）照原本的順序顯示：

- 縮圖、頻道圖、標題與頻道名稱都比旁邊的一般卡片暗。
- 觀看次數那一行的開頭是「會員專屬 · 21 萬次觀看 · …」。「會員專屬」比同一行的其他文字亮。
- 只用灰階，沒有服務的品牌配色與標誌。

## 3. 點選與 `Enter`（REQ-YT-193 (2)(3)）

| 時間 | 操作 | log |
|---|---|---|
| t=16.000 | 點 `vid-m01` 的縮圖 | t=16.058 `[youtube] members-only blocked id=vid-m01` |
| t=19.001 | 焦點在這張卡片（`focus=2`），按 `Enter` | t=19.001 `[youtube] members-only blocked id=vid-m01` |

- 提示：`layout notice rect=446,652,389,40 text=這是頻道會員專屬的影片，加入會員後才能看。`。點選後 0.6 s 的截圖中，提示在畫面下方中間。
- 沒有展開卡，沒有播放畫面。整份 log 沒有 `youtube open video`、`play request`、`play service` 的行。

## 4. 下一部（REQ-YT-193 (b)）

原本的假資料中，`vid-m04` 是推薦清單的第 2 部。`Shift+N` 播的是第 1 部，所以測不出跳過。qa 複製 1 份假資料，只把 `vid-m04` 移到推薦清單的第 1 部。

| 時間 | 操作 | log |
|---|---|---|
| t=8.062 | 播 `vid-003`（用 `youtube-watch-default.json`） | `play service=youtube id=vid-003` |
| t=14.045 | `Shift+N` | `play end id=vid-003 via=next-video license released`，接著 `youtube open video=vid-060` |

`Shift+N` 跳過第 1 部的 `vid-m04`，播第 2 部 `vid-060`。

自動接續：播 `vid-003` 時按 `End` 跳到片尾，log 是 `ended (last frame stays; play button = replay)`，之後沒有開始下一部。程式的自動接續只用在播放清單（`autoplay_next` 是播放清單的下一部，REQ-YT-092）。推薦影片沒有自動接續，所以這一點沒有可以測的情況。播放清單的下一部是 #1094 的範圍。

## 5. 頻道名稱（REQ-YT-193 (c)）

點 `vid-m01` 的頻道名稱（t=8.000）：

```
[browse] t=8.053 youtube channel open via=card
[browse] t=8.070 youtube reply page=channel cards=5 next=false
```

頻道頁照常開啟，沒有 `members-only blocked`。

## 6. 194 (a)：播放時才知道是會員專屬

- 假資料的播放沒有「會員專屬」的失敗可以注入。
- 真實帳號：已登入的 `browse`，用使用者原本的設定（沒有改設定）搜尋 `Drblz9QAZYY`。log 是 `youtube reply page=search cards=20`，`catalog skipped … members=0`。結果中沒有這支影片，第 1 張是另一支一般影片。
- 會員專屬影片清單沒有入口（`docs/qa/Y-MEMBERS-SHELF.md`）。播放清單的下一部要等 #1094。

在 omniplay 的選片畫面，找不到「卡片沒有標記、播放時才知道」的影片。這一項以 CI 的單一測試 `youtube_members_only_at_the_start_is_a_notice` 判定。

## 7. 決定 222

`yt-play aqz-KE-bpKQ 20`：

| 模式 | 結束碼 | 畫面 | 媒體位元組 |
|---|---|---|---|
| 登入 | 0 | `shown=1152 dropped=2` | 24481034 |
| 匿名 | 0 | `shown=1155 dropped=1` | 19574637 |

2 次都沒有 `request failed`。
