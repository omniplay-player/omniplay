# UX-DETAIL-WEBTEXT-NF：詳細頁的季名規則

需求：REQ-UX-013。決定：lead 決定 152（qa `docs/qa/NF-OBS-SN143.md` 第 64b 項）。issue #485。

| 情況 | 顯示的季名 |
|---|---|
| 季有名稱（`short_name` 不是空字串） | 季的名稱 |
| 只有 1 季，季沒有名稱 | 片名（網頁版相同） |
| 2 季以上，某季沒有名稱 | 那一季寫「第 N 季」 |

- 程式：`src/browse_details.rs` 的 `season_name(d, i)`。詳細頁的季名、季選單、播放畫面的選集面板都用它。Netflix 與 Disney+ 用同一個規則。
- 片名來源：詳細資料的片名。沒有詳細資料時，用卡片的片名。有詳細資料但片名是空字串時，寫「第 N 季」。
- 尺寸、顏色、位置不變（`docs/design/UX-DETAIL-WEBTEXT.md` 第 2 節）。不改請求。
