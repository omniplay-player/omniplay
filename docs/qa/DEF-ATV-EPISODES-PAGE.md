# DEF-ATV-EPISODES-PAGE 驗收紀錄（#1120，PR #1123；#1044 第 2 項）

- 執行檔：main `bccb3dff` 的 release build。
- 日期：2026-12-27。
- 執行者：qa。
- 方式：真實的 `browse`（已登入 Apple TV），經 `tools/headless.sh` 執行。開詳細頁，不播放，不用租約。
- 結論：交接單第 7 節的 3 項都通過。#1044 第 2 項也通過。

## 1. 6 部劇

| 片子 | log | 第 1 季的頁面 |
|---|---|---|
| `umc.cmc.6wsi780s…` | `show seasons=5 episodes=50/50 playable=50 pages=6 stopped=end` | `count=10` |
| `umc.cmc.1zzly0va…` | `show seasons=1 episodes=10/10 playable=10 pages=2 stopped=end` | `count=10` |
| `umc.cmc.2yhce9h1…` | `show seasons=2 episodes=16/16 playable=16 pages=3 stopped=end` | `count=8` |
| `umc.cmc.62l8x0ix…` | `show seasons=2 episodes=20/20 playable=20 pages=3 stopped=end` | `count=10` |
| `umc.cmc.5h5mr0sh…` | `show seasons=1 episodes=8/8 playable=8 pages=2 stopped=end` | `count=8` |
| `umc.cmc.4v3f5ood…` | `show seasons=1 episodes=4/4 playable=4 pages=1 stopped=none` | `count=4` |

- 6 部的列出數都等於總數。修正前是 6/50、6/10、11/16、6/20、6/8、4/4（`docs/qa/APPLETV-DETAIL.md`）。
- `6wsi780s` 的第 1 季是 10 集，`2yhce9h1` 的第 1 季是 8 集。
- `6wsi780s` 是 `pages=6 stopped=end`，`4v3f5ood` 是 `pages=1 stopped=none`。和交接單相同。
- `1zzly0va` 不在這次首頁的排裡。我用選片畫面搜尋片名，在 Apple TV 篩選下開它的詳細頁。

## 2. 新的 log 行

每部劇都有 1 行：

```
[appletv] episodes data keys=channels,episodes,episodesContentPersonalizedInfo,episodesPlayables,playables,seasonSummaries,selectedEpisodeIndex,totalEpisodeCount
```

這行只有 key 名稱，和 APPLETV-OBS10 記的網頁版第 1 次回應相同。

## 3. log 的內容

- 2 次執行的 `[appletv]` log 行沒有 cookie、token 的值，也沒有網址的查詢值。
