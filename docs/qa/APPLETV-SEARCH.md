# APPLETV-SEARCH 驗收紀錄（#1045，PR #1116）

- 執行檔：main `48d391c4` 的 release build。
- 日期：2026-12-27。
- 執行者：qa。
- 方式：真實的 `browse`（已登入 Apple TV），經 `tools/headless.sh` 執行。不播放，不用租約。這台是合併模式。
- 網頁版對照：測試瀏覽器 9339，不加 `--play`。只記片子 id、類型、數量與順序，不記片名。
- 搜尋詞：「太空」（2 個字）。
- 結論：第 1～6 項通過。第 3 項的片名用片子 id 比對，沒有比對片名的文字。

## 1. 第 1 項：搜尋與請求

```
[browse] t=11.615 page=search ready service=disney ms=313 count=8
[appletv] search shelves=1 results=10
[browse] t=11.836 page=search ready service=appletv ms=534 count=10
[browse] t=12.076 page=search ready service=netflix ms=774 count=48
[ui] merged list page=search filter=all items=66
```

- Apple TV 有 10 個結果。
- log 有 `search` 的結果行。log 沒有記請求的路徑，所以 `search/hints` 是否送出，要看程式。PR #1116 的程式只送 `search`。

## 2. 第 2 項：`topResultsOnly`

- 程式的常數是 `true`（`TOP_RESULTS_ONLY`），和 APPLETV-OBS9 觀察的網頁版相同。
- log 不印請求的參數，所以這項照程式與 CI 判定。

## 3. 第 3 項：結果和網頁版相同（前 5 個）

網頁版的回應：`data.canvas.shelves[]` 有 1 個 shelf，`displayType=cardLockup`，10 個項目（`Show` 9 個、`Movie` 1 個）。

我在選片畫面逐張開 Apple TV 的結果，記下 `page=details open` 的 id 與類型：

| 順序 | 網頁版 | 選片畫面 |
|---|---|---|
| 1 | `Show umc.cmc.6wsi780s…` | `umc.cmc.6wsi780s…` `kind=show` |
| 2 | `Show umc.cmc.5983fipz…` | `umc.cmc.5983fipz…` `kind=show` |
| 3 | `Show umc.cmc.2l8p785o…` | `umc.cmc.2l8p785o…` `kind=show` |
| 4 | `Show umc.cmc.12l86ri6…` | `umc.cmc.12l86ri6…` `kind=show` |
| 5 | `Show umc.cmc.3lvo8a7e…` | `umc.cmc.3lvo8a7e…` `kind=show` |

- 前 5 個的 id、類型與順序都相同。
- 片名：log 沒有片名的文字，我也沒有截真實服務的畫面。片名和 id 來自回應的同 1 個項目，所以這次只比對 id。
- 合併模式的排法：每 3 張是 Netflix、Disney+、Apple TV 的順序。例如第 1 排第 0、1、2 張是 Netflix、Disney+、Apple TV。

## 4. 第 4 項：按下 1 部劇

- 5 部都開了劇的詳細頁，log 有 `[appletv] show seasons=...`。例如 `umc.cmc.6wsi780s…` 是 `show seasons=5 episodes=6/50 playable=6`。
- 列出的集比總數少，這是 DEF-ATV-EPISODES-PAGE 的缺陷，不在這次的範圍內。

## 5. 第 5 項：合併模式的搜尋

- 3 個服務都有 `page=search ready`，沒有「Apple TV 搜尋失敗」的組，也沒有失敗的 log 行。
- 篩選「全部」（`filter=all`）時有 Apple TV 的結果，共 66 個項目。

## 6. 第 6 項：log 的內容

- 2 次執行的 `[appletv]` log 行沒有 cookie、token 的值，也沒有網址的查詢值。
- 新的 log 行 `search shelves=1 results=10` 沒有搜尋詞。
