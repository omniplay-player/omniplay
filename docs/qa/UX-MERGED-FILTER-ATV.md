# UX-MERGED-FILTER-ATV 驗收紀錄（#1122，PR #1125）

- 執行檔：main `66ce5284` 的 release build。
- 日期：2026-12-27。
- 執行者：qa。
- 方式：真實的 `browse`（已登入 3 個服務），經 `tools/headless.sh` 執行。不播放，不用租約。這台是合併模式。
- 搜尋詞：「太空」（2 個字）。3 個服務都有結果。
- 結論：第 1、3 項通過。第 2 項的輪流通過，來源標示沒有在畫面上確認。

## 1. 第 1 項：篩選有 Apple TV

```
[ui] layout filter page=search sel=0 strip=0,148,1920,56 rects=36,160,76,32;116,160,92,32;212,160,100,32;317,160,109,32
[ui] merged list page=search filter=all items=66
[browse] t=22.000 focus page=search filter=appletv
[browse] t=23.000 list filter=appletv
[ui] merged list page=search filter=appletv items=10
```

- 篩選有 4 項。我按右鍵 3 次，焦點依序是 `netflix`、`disney`、`appletv`。
- 按 Enter 後 log 有 `list filter=appletv`。清單只剩 Apple TV 的 10 個結果。
- 第 1 張卡片是 `umc.cmc.6wsi780s…`（Apple TV 的劇）。

## 2. 第 2 項：「全部」的輪流與來源標示

我在「全部」開第 1 排的前 6 張，記下 `page=details open` 的 id：

| 位置 | id | 服務 |
|---|---|---|
| 第 0 張 | `81021929` | Netflix |
| 第 1 張 | 40 字元以上（log 過濾後是 `<long>`），下一行是 `[disney] details` | Disney+ |
| 第 2 張 | `umc.cmc.6wsi780s…` | Apple TV |
| 第 3 張 | `81010971` | Netflix |
| 第 4 張 | 40 字元以上，下一行是 `[disney] details` | Disney+ |
| 第 5 張 | `umc.cmc.5983fipz…` | Apple TV |

- 順序是 Netflix、Disney+、Apple TV 輪流。通過。
- 來源標示：log 沒有卡片的來源標示，我也沒有截真實服務的畫面。所以這項沒有在畫面上確認，只有 PR 的測試。

## 3. 第 3 項：我的清單

```
[browse] t=36.039 page=my open services=netflix,disney
[ui] layout filter page=my sel=0 strip=0,80,1920,56 rects=64,92,76,32;144,92,92,32;240,92,100,32
[ui] merged list page=my filter=all items=2
```

- 搜尋頁的篩選停在 Apple TV 時，我切到「我的清單」。
- 我的清單的篩選有 3 項，沒有 Apple TV。選的是第 0 項（全部），清單是 `filter=all`。通過。

## 4. log 的內容

- `[appletv]` 的 log 行沒有 cookie、token 的值，也沒有網址的查詢值。
