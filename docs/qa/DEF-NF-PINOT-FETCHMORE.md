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

## v0.6.0-rc.1 重測

- **版本：** v0.6.0-rc.1（`ac350aa67`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `cfbbd0cc7c7c384a`）
- **判定：** PASS（不用帳號的範圍，帳號實測另記）
- **日期：** 2026-12-21 10:31:31～10:31:39
- **執行環境：** 每次用新的暫時 `HOME` 與 4 個 `XDG_*`。加主 tree 的 `tools/headless.sh`，設 `OMNIPLAY_NO_AUDIO=1` 與 `NFVIEW_UI_LAYOUT=1`，每次加 `timeout 90`。指令是 `browse --fake tests/fixtures/browse`，假資料取自 `ac350aa67`。沒有送服務的請求。負載（1 分鐘平均）15.68。和 TD-NF-HOME-PINOT 共用同 1 次 `browse --fake`

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| 1. 變數和 qa 報告相同 | PASS | 引用 rc 的 `cargo test`（`docs/releases/v0.6.0-rc.1.log`）：`catalog_pinot::tests::fetch_more_request` 是 ok |
| 1. 第 1 次的 cursor 不是 null | PASS | 同上：`catalog::tests::pinot_first_fetch_more_cursor`、`pinot_home_rows_order_billboard` 都是 ok |
| 2. `errors` 的診斷行 | PASS | 同上：`catalog_pinot::tests::errors_diag_format`、`catalog::tests::pinot_errors_logged` 都是 ok |
| `browse --fake`（platform 的腳本 `2:key=enter;4:key=down;5:key=right;6:key=down;8:key=q`） | PASS | 結束碼 0。`profile service=netflix switched #1`，`page=home ready ms=502 rows=11 min_items=5`，`billboard service=netflix id=81005`，焦點 `row=1 col=0` → `row=1 col=1` → `row=2 col=0`，`quit via=Q`。log 的 `pinot` 0 行（`--fake` 不經過 `Catalog`），`panic` 0 行。`rows=11` 和 main 上 DEF-NF-PINOT-FETCHMORE 合併時相同 |
| 3. build、test | PASS | 引用 rc 的 `cargo test`（`docs/releases/v0.6.0-rc.1.log`）：lib `925 passed; 0 failed; 4 ignored`，`omniplay` 執行檔 `24 passed` |
| 4. Netflix 帳號實測（TD-NF-HOME-PINOT 驗收 6 重做） | — | 帳號實測：見本節的「Netflix 帳號確認」。main 上的結果：PASS（W1 與 O1 7 個，W1 與 W2 7 個，`pinot failed` 0 行） |

### Netflix 帳號確認（2026-12-21，租約 RC-v0.6.0-NF）

- **依據：** `handoff/RC-v0.6.0-pm.md` 第 3 節。lead 發的租約，10:30 歸還。
- **方式：** `tools/nflease.py run` 開 rc.1 的 `browse` 1 次（10:29:03～10:29:46）。加主 tree 的 `tools/headless.sh`，聲音送到它的無聲裝置。設 `NFVIEW_AUDIO_STATS=1` 與 `NFVIEW_UI_LAYOUT=1`。不截圖。
- **腳本：** t=8 滑鼠移到第 0 排第 1 張，t=9.5 點卡片的 ▶，t=22 按 `→`（跳轉 1 次），t=34 按 `Esc`。
- **使用者的程序：** 開始前看使用者 browse 的 log，在 Netflix 首頁，沒有播放。

| 項目 | 結果 | log |
|---|---|---|
| 首頁的 Pinot | PASS | `[catalog] pinot cache: read from models.graphql assignment`，`section=netflix ready title=Netflix rows=20`。`pinot failed` 0 行，`pinot errors` 0 行 |
| 卡片 ▶ 直接播放 | PASS | `card play id=81739044`、`play direct load ... kind=show`、`play pick season=1 episode=6 id=81739063 resume=true`、`play request ... direct=true`、`play start position ... start_s=2282 (bookmark)`、`loading hide reason=frame`。`page=details open` 0 行 |
| 預設音軌 | PASS | `[nfsource] audio default lang=ko index=0 native=yes`。stats `track=韓語 [原始]` |
| 跳轉 | PASS | `seek via=right target=2299.867 from=2289.867`，`seek lowres=on generation 2`，`seek first frame ... after 343 ms`，`seek lowres end generation 2: back to 1920x1080 ... 698.0 ms after the seek` |
| 結束與 license | PASS | t=34.462 `play end id=81739063 via=Esc license released ... release_ms=447`，`page=home back from play id=81739044 top=0`。`license request` 1 次。`E123`、`Quota`、`LEASE WARN` 0 行，`panic` 0 行，結束碼 0 |
| 主打區 | 未驗證 | `billboard service=netflix id=83143797`（可以播放的電影）。主打區是季或還沒上線的情況沒有遇到，`[catalog] billboard:` 0 行 |
