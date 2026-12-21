# qa 報告：DEF-EP-NOTITLE 診斷

- **依據：** `docs/triage/DEF-EP-NOTITLE.md` 第 2 節。triage 的執行步驟與診斷 build（基底 main `49ca84f5`，`EPISODE_FIELDS` 加 `regularSynopsis`，印 `[diag-ep]` 行），lead 核准（決定 133 第 4 點）。
- **日期：** 2026-12-20
- **租約：** DEF-EP-NOTITLE（lead 發，到 22:16）。21:38 歸還。
- **omniplay：** 用 `tools/nflease.py run` 執行 1 次 triage 的 `diag-ep.sh`。3 部片各送 1 次 `catalog seasons` 與 1 次第 1 季的 `catalog episodes`，共 6 個目錄請求。不播放，不開視窗。結束碼 0，沒有錯誤行。
- **網頁版：** lead 開的測試瀏覽器（CDP 9336）。用 `Page.navigate` 開 A 與 C 的 `/title/<id>`。沒有點海報、圖片與集的列。結束時回到 `about:blank`。
- **記錄規則：** 只記鍵名、型別、字數與集數。不記集名、簡介的內容與 id。

| 片 | 說明 |
|---|---|
| A | 使用者截圖的片（triage 的推論） |
| B | 集名也是「第 N 集」，網頁版的清單有簡介欄位（NF-OBS-1219 第 39 項） |
| C | 對照組，使用者在 omniplay 播過的影集 |

## omniplay 的 `[diag-ep]`

每部片的前 3 行（季 id 與集 id 換成 `<id>`）：

```
A [diag-ep] season=<id> idx=0 ep=<id> keys=bookmarkPosition,creditsOffset,interestingMoment,runtime,summary,synopsis,title title=atom/chars=5 synopsis=atom/empty regularSynopsis=missing/none
A [diag-ep] season=<id> idx=1 ep=<id> keys=bookmarkPosition,creditsOffset,interestingMoment,runtime,summary,synopsis,title title=atom/chars=5 synopsis=atom/empty regularSynopsis=missing/none
A [diag-ep] season=<id> idx=2 ep=<id> keys=bookmarkPosition,creditsOffset,interestingMoment,runtime,summary,synopsis,title title=atom/chars=5 synopsis=atom/empty regularSynopsis=missing/none
B [diag-ep] season=<id> idx=0 ep=<id> keys=bookmarkPosition,creditsOffset,interestingMoment,runtime,summary,synopsis,title title=atom/chars=5 synopsis=atom/chars=44 regularSynopsis=missing/none
B [diag-ep] season=<id> idx=1 ep=<id> keys=bookmarkPosition,creditsOffset,interestingMoment,runtime,summary,synopsis,title title=atom/chars=5 synopsis=atom/chars=38 regularSynopsis=missing/none
B [diag-ep] season=<id> idx=2 ep=<id> keys=bookmarkPosition,creditsOffset,interestingMoment,runtime,summary,synopsis,title title=atom/chars=5 synopsis=atom/chars=33 regularSynopsis=missing/none
C [diag-ep] season=<id> idx=0 ep=<id> keys=bookmarkPosition,creditsOffset,interestingMoment,runtime,summary,synopsis,title title=atom/chars=5 synopsis=atom/chars=45 regularSynopsis=missing/none
C [diag-ep] season=<id> idx=1 ep=<id> keys=bookmarkPosition,creditsOffset,interestingMoment,runtime,summary,synopsis,title title=atom/chars=6 synopsis=atom/chars=42 regularSynopsis=missing/none
C [diag-ep] season=<id> idx=2 ep=<id> keys=bookmarkPosition,creditsOffset,interestingMoment,runtime,summary,synopsis,title title=atom/chars=4 synopsis=atom/chars=33 regularSynopsis=missing/none
```

所有集的統計：

| 片 | 集數 | `title` 是 `chars=` | `synopsis` 是 `chars=` | `synopsis` 是 `empty` | `regularSynopsis` |
|---|---|---|---|---|---|
| A | 16 | 16 | 0 | 16 | 16 集都是 `missing/none` |
| B | 16 | 16 | 16 | 0 | 16 集都是 `missing/none` |
| C | 20 | 20 | 20 | 0 | 20 集都是 `missing/none` |

- 每集的鍵都是同樣 7 個，沒有 `regularSynopsis`。
- A 的 `synopsis` 是 `atom`，內容是空字串。

## 網頁版

| 項目 | A | C |
|---|---|---|
| 集清單第 1～3 列的集名 | 都是「第 N 集」（5 個字） | 不是「第 N 集」 |
| 集清單第 1～3 列的簡介 | 沒有簡介的元素（`.titleCard-synopsis` 0 個） | 有，字數 45、42、33 |
| `PreviewModalEpisodeSelectorSeasonEpisodes` 的簡介 | 16 集的 `text` 都是空字串 | 20 集的 `text` 都有值 |

- 簡介的位置：`PreviewModalEpisodeSelectorSeasonEpisodes` 回應的 `data.videos[].episodes.edges[].node.contextualSynopsis.text`（`node` 下第 1 層的 `contextualSynopsis`，第 2 層的 `text`）。`contextualSynopsis` 的鍵：`__typename`、`evidenceKey`、`text`。
- C 網頁版第 1～3 列的簡介字數（45、42、33），和 omniplay `synopsis` 的字數相同。
- A 的 `DetailModal` 送了 2 次。`data.unifiedEntities[].currentEpisode.contextualSynopsis.text` 在第 1 次是空字串，第 2 次有值。這是詳細視窗上方「目前這集」的簡介，不是集清單 **[不確定]**。

## 判讀（triage 第 2 節的表）

- **A：第 3 列「網頁版也沒有簡介」。** omniplay 的 `synopsis` 是空的，網頁版的集清單也沒有簡介（GraphQL 的 `text` 是空字串，畫面沒有簡介）。集名「第 N 集」在網頁版也相同。服務的資料本來就沒有，不是缺陷。
- B、C：Falcor 的 `synopsis` 每集都有值。`regularSynopsis` 3 部片都沒有這個鍵，所以第 1 列的做法不適用。

## 原始資料

- qa scratchpad 的 `epn/diag.txt`（`diag-ep.sh` 的輸出）、`nfa/web_epn.mjs` 與輸出的 JSON（本機，沒有 commit）。JSON 的 `selfScan` 0 筆。
