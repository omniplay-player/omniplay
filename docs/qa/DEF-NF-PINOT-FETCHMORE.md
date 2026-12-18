# qa 報告：DEF-NF-PINOT-FETCHMORE（Netflix 帳號實測）與 NF-OBS-NEXT 第 34 項

- **Issue：** #369（PR #372）
- **內容：** TD-NF-HOME-PINOT 驗收 6 重做，同一次做 NF-OBS-NEXT 第 34 項。
- **合併 commit：** `7b97578a`（0.6.0）。執行檔：用 `git archive` 取出後 build，31317336 bytes，和 platform 的報告相同。sha256 開頭 `6703083be47cdb11`。
- **日期：** 2026-12-18 21:34～21:37
- **租約：** `DEF-NF-PINOT-FETCHMORE`（lead 發，到 21:54）。`omniplay` 的指令都在同 1 次 `tools/nflease.py run` 內執行。omniplay 沒有播放。21:37 歸還。
- **網頁版：** lead 開的測試瀏覽器（CDP `127.0.0.1:9336`，無頭）。
  - W1 出現設定檔選擇畫面，點 #2 1 次。W2 沒有出現。
  - 捲動只用 `window.scrollBy`。結束時回到 `about:blank`。
- **同時播放：** 使用者在 `w1A:pBV` 播 Disney+（log 是 Disney+ 的進度回報）。
- **報告位置：** 這次的結果不加在 `docs/qa/TD-NF-HOME-PINOT.md`。
  - 原因：`src/catalog_pinot.rs` 的測試從該檔的「DEF-NF-PINOT-FETCHMORE」一節讀到檔尾（review N2）。在檔尾加新的一節，`cargo test` 會失敗。

## 驗收 6 重做：PASS

- Pinot 成功。2 個指令都沒有 `pinot failed` 與 `pinot errors`。

| log | `catalog home 10 1` | `browse` |
|---|---|---|
| `pinot cache: read from models.graphql assignment` | 1 行 | 1 行 |
| `pinot failed` | 0 行 | 0 行 |
| `pinot errors` | 0 行 | 0 行 |
| `license`、`E123`、`Quota`、`LEASE`、`panic` | 0 行 | 0 行 |

| 排 | W1（21:34:52） | W2（21:36:27） | O1（21:35:07） | O1 的 `context` |
|---|---|---|---|---|
| 1 | 重新回味 | 重新回味 | `<設定檔>`，請繼續觀賞 | `continueWatching` |
| 2 | `<設定檔>`，請繼續觀賞 | `<設定檔>`，請繼續觀賞 | 重新回味 | （空） |
| 3 | 因為您觀賞過《薛西弗斯的神話》 | 因為您觀賞過《薛西弗斯的神話》 | 因為您觀賞過《薛西弗斯的神話》 | （空） |
| 4 | 因為您觀賞過《兒子的戰爭》 | 因為您觀賞過《兒子的戰爭》 | 因為您觀賞過《兒子的戰爭》 | （空） |
| 5 | 接下來就看這部 | 接下來就看這部 | 接下來就看這部 | （空） |
| 6 | （沒有名稱） | （沒有名稱） | 國際不凡小人物電視戲劇 | （空） |
| 7 | 國際對抗強權電視戲劇 | 國際對抗強權電視戲劇 | 精彩冒險任君挑選 | （空） |
| 8 | 令人神魂顛倒的節目 | 因為您觀賞過《德魯納酒店》 | 韓國另類幽默喜劇節目 | （空） |
| 9 | 國際浪漫節目 | 韓國製作 | 國際對抗強權電視戲劇 | （空） |
| 10 | Netflix 最新作品 | Netflix 最新作品 | Netflix 最新作品 | （空） |

| 項目 | 判定 | 證據 |
|---|---|---|
| W1 與 O1 相同的排名稱數 ≥ W1 與 W2 相同的數 | PASS | W1 與 O1：7 個。W1 與 W2：7 個。沒有名稱的排不算，只有順序不同的排也算相同 |
| `pinot failed` | 沒有 | 2 個指令都是 0 行 |
| `browse` | 結束碼 0 | `section=netflix ready rows=20`，`billboard service=netflix id=81906582`，「我的清單」頁 `service=netflix rows=1`，`quit via=Q` |

- 上次（`191cc56e`）是 W1 與 O1 4 個、W1 與 W2 6 個，種類 `graphql error`。
- O1 的第 1、2 排和網頁版的順序相反。網頁版第 1 排是「重新回味」，O1 是「請繼續觀賞」。
- O1 第 2～10 排的 `context` 是空字串。上次的 `loco` 排有 `genre`、`similars`、`watchAgain` 這類值。
- `catalog home 10 1` 每排只印 1 部，所以沒有判讀每排的張數（lead 的注意：開始時最多 13 部不算失敗）。
- `FetchMoreSections` 成功的證據是推論 **[推論]**：
  - 成功時沒有 log。
  - 網頁版捲動前的首頁只有 7 排。O1 拿到 10 排，`pinot failed` 0 行。
  - 所以 omniplay 至少送了 1 次 `FetchMoreSections` 並成功。

## NF-OBS-NEXT 第 34 項：網頁版 `FetchMoreSections` 的本文

- 來源：W1、W2 的 `Network.requestWillBeSent` 的 `postData`，各 6 次，共 12 次。
- 沒有記 `pageId`、cursor 的值與 header。

| 項目 | 結果（12 次都相同） |
|---|---|
| 本文的鍵名 | `operationName`、`variables`、`extensions` |
| 本文有沒有 `query` 欄位 | 沒有 |
| `extensions` 的鍵名 | `persistedQuery` |
| `persistedQuery` 的鍵名 | `id`、`version` |
| `persistedQuery.id` | `23353d4c-804d-4494-8461-d534c2761004` |
| `persistedQuery.version` | `102` |
| 回應 | 12 次都是 HTTP 200，回應沒有 `errors` |
| 第 1 次的 `sectionsAfterCursor` | 不是 null（base64 的 JSON，長度 156） |

- **和 omniplay 不同：** omniplay 送的 `id` 是 `9c523c6d-5a35-4420-aa9e-369570afc52d`。
  - 這個值在 `src/catalog_pinot.rs` 的 `FETCH_MORE_ID` 與 `docs/catalog/api.md` 2.1.3。
  - 來源是 DEF-NF-WEB-ORDER-obs O1 第 3 項。
  - 現在的網頁版用 `23353d4c-…`。`version` 2 邊都是 102。
- 用舊的 `id`，這次 Pinot 仍然成功（見上一節的推論）。服務之後不接受舊的 `id` 時，會出現 `pinot errors`。要不要改成新的值，由 lead 決定。

## 原始資料

- qa scratchpad 的 `nfa/web_pinot2.mjs`、`fm/run.sh`、`fm/w1.json`、`fm/w2.json`、`fm/o1.txt`、`fm/o1.err`、`fm/b.log`（本機，沒有 commit）。
