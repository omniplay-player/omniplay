# UX-TRAILER-DSN：Disney+ 詳細頁的預告區塊

需求：REQ-UX-086（REQ-UX-072 的 Disney+ 部分）。issue #439。lead 決定 54、74、125、137、146。

來源：

- 網頁版的觀察：`docs/qa/NF-OBS-DSN-1221.md` 第 55～58 項。
- Netflix 的區塊：`docs/design/UX-TRAILER-LIST.md`（第 1 版是 UX-TRAILER-BTN）。本任務沿用它的版面、互動與 log。

本任務不做：

- 網頁版動作列的預告鍵（第 55 項）。omniplay 的上方按鈕列不加預告鍵（lead）。
- 網頁版的「額外收錄」分頁（決定 146 第 2 點）。
- explore 版本改成 `v1.21`（決定 146 第 3 點）。

## 1. 版面

和 Netflix 的區塊相同，數值都在 `src/theme.rs` 的 `theme::detail`（`TRAILER_*`），不加新的數值。

- 位置：電影在資訊區下面。影集在集數清單下面。2 個服務的規則相同。
- 項目數：1 個（`trailer` 動作只有 1 個）。所以區塊是 1 列，高 224（`TRAILER_SECTION_H`）。
- 項目：縮圖 242×137。下方 6 是標題（16px 白字 1 行，太長截斷）。
- 長度：不畫。`trailer` 動作沒有長度欄位（第 56 項）。
- 沒有 `trailer` 動作：沒有區塊，不留空位（第 58 項）。
- 上方按鈕列不變，不加預告鍵。

```
資訊區（年份、分級、簡介）
── 12 ──
預告及更多資訊（24px，白）
── 12 ──
┌ 詳細頁的大圖 242×137 ┐
│          ▶           │
└──────────────────────┘
── 6 ──
預告（visuals.displayText）
```

## 2. 縮圖與標題

| 元件 | 來源 | 沒有時 |
|---|---|---|
| 標題 | `trailer` 動作的 `visuals.displayText`（去頭尾空白） | 「預告片」（和 Netflix 相同） |
| 縮圖 | 詳細頁的大圖（`Details::backdrop`：`visuals.artwork.standard` 的 `background`、`hero`、`tile`，比例 1.78） | 灰色（`STILL_BG`） |

選大圖的理由：

- `trailer` 動作沒有圖片欄位（第 56 項）。
- 大圖是 16:9，和縮圖 242×137 的比例接近，蓋滿時裁切少。
- 詳細頁已經下載大圖。縮圖用同一個快取鍵（片子的鍵），不再下載（`browse_details::trailer_image_key`）。圖不是大圖時（Netflix 的預告圖），仍用預告的鍵，Netflix 不受影響。

大圖上的預告標題不另加文字。播放三角形和 Netflix 相同（白色，中性色，REQ-UX-050）。

## 3. 資料

- 來源：`getPage` 的 `data.page.actions[]` 中，第 1 個 `type` 是 `trailer` 而且有 `resourceId` 的動作（`disney_catalog::page_trailer`）。
- 預告 id：`resourceId`。播放時當 `mediaPayload` 的 `playbackId`（第 56 項）。含空白或控制字元、超過 4096 bytes 時不採用（它會放進請求標頭）。
- 讀取時機：`Source::detail_more`（詳細頁資料載入後 1 次）。讀 `details` 剛取得的 `getPage`（`entity_page` 保留 30 秒）。不送請求。超過 30 秒時沒有預告，log 印 1 行。
- 模型：`DetailModal { trailer_id, trailers: [1 個項目] }`，其他欄位是空的。`DetailsState` 的規則照 UX-TRAILER-LIST 第 4 節。
- log：`[disney] page actions types=<type 清單>`。只有 type 名稱（只留英數字與 `_`），沒有 id。

## 4. 互動

照 UX-TRAILER-LIST 第 3 節，只有 1 個項目：

- 點項目或焦點在項目上按 `Enter`：播預告。先顯示載入畫面（REQ-UX-070）。
- `Tab`：播放 → 第 1 個項目 → 播放。Disney+ 沒有我的清單按鈕時跳過。
- 播完、按返回或 `Esc`：回到同一個詳細頁，焦點在預告項目。
- 播放畫面：一般的播放畫面，沒有下一集、選集清單、跳過按鈕（`trailer::config`）。

## 5. 播放路徑（硬界線）

Disney+ 的預告有加密（第 57 項）。REQ-UX-072 的「沒有加密訊號時用 libav」不適用。

1. `trailer::disney_open` 呼叫 `disney_play::open_trailer_with`。
2. `Account::trailer_url`：先查廣告方案（`me`），再送 `mediaPayload`（`SCENARIO` `ctr-regular`，`playbackId` 是預告的 `resourceId`）。不送 `getPage`、`getDeeplink`。log 印 `[disney] playback kind=trailer`。正片的 `Account::playback` 印 `kind=main`。
3. 播放清單沒有加密訊號（`Protection::Clear` 或沒有 PSSH）：錯誤，停止。不改用 libav，不另找串流（決定 54）。
4. 引擎的來源有 PSSH 與 `DisneyLicense`。影片走 CDM `DecryptAndDecodeFrame`，取 1 次 license。和正片同一條路徑。
5. 結束：`DisneyLicense::release` 照正片的處理，不送 release 請求。
6. 進度：`Progress` 的傳送函式不送任何請求（`disney_play::no_progress`），播放畫面也不給它狀態（`trailer::no_reports`）。

## 6. 假資料

`tests/fixtures/browse/disney-titles-trailer.json`（搜尋 `預告測試 D+`）：

| id | 片子 | 預告 |
|---|---|---|
| `entity-00000000-0000-4000-8000-000000009101` | 電影 | `trailer`：`content` `encrypted`（播 Sintel，走 CDM），標題「預告」，沒有 `image`（縮圖是大圖） |
| `entity-00000000-0000-4000-8000-000000009102` | 1 季 2 集的影集 | 沒有 |

- Disney+ 假資料的 `trailer` 保留 `title`，沒有 `image` 時用片子的大圖（和實際服務相同）。
- 假目錄開詳細頁時仍印 `[fake] detailmodal`，和沒有本功能時相同（請求的種類與次數不變）。
