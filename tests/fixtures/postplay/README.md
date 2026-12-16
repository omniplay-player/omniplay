# postplay 假回應

`episode.json` 是 Falcor `["videos",81697779,"postplay"]` 的假回應，給 `src/catalog.rs` 的單元測試用（DEF-NEXT-START-POS）。

- 結構照 qa 的紀錄：`postplay.value[0]` 的 `items[0].actions[0]` 與 `currentEpisodeSeamlessData`（`docs/qa/DEF-NEXT-START-POS.md` 第 2 節）。
- 欄位名稱照 `docs/qa/R-UXDATA-obs.md` B3。
- 數值照 qa 的紀錄（片子 id 與時間位置）。片名與其他值是假的。
