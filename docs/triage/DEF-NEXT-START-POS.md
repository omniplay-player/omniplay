# DEF-NEXT-START-POS：換到下一集時的開始位置

lead 交接單 `wt/lead-build/triage-next-start-pos.md`。triage，2026-12-17。只查程式、公開資料與現有文件。沒有播放，沒有送 Netflix 的請求。

## 1. 結論

- 來源不能只靠程式確定。要用帳號觀察 1 次（第 5 節），排進下一次 Netflix 觀察。
- 「下一集本來就有觀看進度」的可能性較高（第 3 節）。理由：
  - UX-OBS-2 的影集是「繼續觀看」第 1 張，使用者正在看這部影集，下一集可能有進度。
  - R-UXDATA 自動換集時，第 2 集從開頭播放，並在第 5.9 秒出現「略過介紹」按鈕。網頁版沒有自動跳過片頭。
- omniplay 現在的換集也用 bookmark（第 4 節）。如果觀察證實是 bookmark，omniplay 的規則已經相同，只要確認 bookmark 是最新的。
- 片頭與前情提要的位置有資料來源（第 2 節）。如果觀察證實網頁版跳過片頭或前情提要，可以用這些欄位修正。

## 2. 片頭、前情提要、片尾的欄位

| 欄位 | 意思 | 來源 | omniplay 有沒有讀 |
|---|---|---|---|
| Falcor `videos.<id>.creditsOffset`（秒） | 片尾名單開始的位置 | `src/catalog.rs` 34、614 行 | 有。`credits_offset_s`，用在倒數與「看完」的判斷 |
| Falcor `videos.<id>.bookmarkPosition`（秒） | 觀看進度。沒有時是 -1 | `src/catalog.rs` 34 行 | 有。`bookmark_s` |
| `metadata` 端點的 `skipMarkers.credit.start`、`.end`（毫秒） | **片頭**（opening credits）。Kodi 外掛的按鈕文字是「Skip intro」 | `plugin.video.netflix` 的 `services/playback/markers.py` 39 到 52 行，字串 30076 | 沒有。`docs/catalog/api.md` 2.3.3 節列為備用來源 |
| `metadata` 端點的 `skipMarkers.recap.start`、`.end`（毫秒） | 前情提要。按鈕文字「Skip recap」 | 同上，字串 30077 | 沒有 |
| `metadata` 端點的 `watchedToEndOffset` | 「看完」的位置 | `services/playback/am_playback.py` 41 到 47 行 | 沒有 |
| 網頁 GraphQL `PlayerMetadataData` 的 `startCreditOffsetMs`、`endCreditOffsetMs` | 依 Netflix 的命名，`credit` 是片頭 | R-UXDATA B1 節。數值沒有記錄 | 沒有 |
| 網頁 GraphQL `PlayerMetadataData` 的 `startRecapOffsetMs`、`endRecapOffsetMs` | 前情提要 | 同上 | 沒有 |
| Falcor `videos.<id>.postplay` 的 `seamlessStart`、`seamlessStartMillis`、`seamlessEnd`、`seamlessEndMillis` | 換集時銜接的位置 | R-UXDATA B2 節。數值沒有記錄 | 沒有 |

修正 R-UXDATA B1 節的判讀：

- 該節寫「`PlayerMetadataData` 只有前情提要與片尾名單的位置，沒有片頭」。
- Netflix 的 `credit` 指片頭的工作人員名單。Kodi 外掛用 `skipMarkers.credit` 做「略過介紹」。片尾的位置另用 `creditsOffset` 與 `logicalEndOffsetSec`。
- 所以 `startCreditOffsetMs`、`endCreditOffsetMs` 很可能就是片頭的位置。**[不確定]** 要用第 5 節的數值確認。

## 3. 2 次網頁版觀察的比較

| 項目 | R-UXDATA（2026-12-15） | UX-OBS-2 |
|---|---|---|
| 怎麼換集 | 倒數結束，自動播放第 2 集 | 倒數結束，自動播放下一集 |
| 下一集的開始位置 | 開頭。第 5.9 秒有「略過介紹」按鈕 | 第 32 秒 |
| 下一集有沒有進度 | 沒有記錄 | 沒有記錄。影集是「繼續觀看」第 1 張 |
| 片頭的位置 | 沒有記錄 | 沒有記錄 |

- R-UXDATA 的「略過介紹」按鈕在第 5.9 秒仍然顯示，表示網頁版沒有跳過片頭。2 次的換集方式相同，所以 UX-OBS-2 的 32 秒不太可能是「自動跳過片頭」。
- 32 秒仍可能是「自動跳過前情提要」或 `seamlessStart`。這 2 個沒有資料可以排除。
- 網頁 UI 的換集程式（不在 cadmium 播放器核心中）沒有取得。cadmium 6.0055 中的 `autoSkip` 只用在廣告（位移 1194058、1506039）。

## 4. omniplay 現在的做法

- 換集：`play_next`（`src/browse.rs`）照「在詳細頁選這一集」播放。開始位置由 `play_title`（`src/browse.rs` 2271 到 2283 行）決定。
- 規則：`playreport::start_position_s`（`src/playreport.rs` 85 行）。有 bookmark 時從 bookmark 開始。已經「看完」（依 `creditsOffset` 與片長）時從 0 開始。沒有 bookmark 時從 0 開始。
- bookmark 取自詳細頁開啟時讀的集清單。播放期間不重新讀，所以下一集的 bookmark 可能是詳細頁開啟時的值。

## 5. 要用帳號觀察的項目（排進下一次 Netflix 觀察，不另發租約）

用 1 部影集的連續 2 集（第 N 集、第 N+1 集）。第 N+1 集最好沒有觀看進度，這樣結果最好判讀。

觀察前（omniplay，不播放）：

1. `omniplay catalog episodes <季 id>`：記錄第 N+1 集的 `bookmark`。

網頁版（記數值。這些是內容的時間位置，不是帳號資料）：

1. 第 N 集播放時：`PlayerMetadataData` 的 `startRecapOffsetMs`、`endRecapOffsetMs`、`startCreditOffsetMs`、`endCreditOffsetMs`、`logicalEndOffsetSec`。
2. 第 N 集：Falcor `postplay` 的 `seamlessStart`、`seamlessStartMillis`、`seamlessEnd`、`seamlessEndMillis`、`seamlessCountdownSeconds`。也記錄 `postplay` 中其他名稱含 `seamless` 或 `start` 的欄位名稱。
3. 第 N 集：倒數按鈕出現時的 `currentTime`。
4. 自動換到第 N+1 集後：第 1 次讀到的 `currentTime`，與第 N+1 集的 `PlayerMetadataData` 的 4 個 `*OffsetMs`。
5. 第 N+1 集：「略過介紹」與「略過前情提要」按鈕出現與消失的 `currentTime`。

判讀（triage 收到後做）：

| 第 N+1 集的開始位置 | 判斷 | omniplay 要改的地方 |
|---|---|---|
| 等於觀察前的 bookmark | 下一集的觀看進度 | 規則已經相同。換集前重新讀下一集的 bookmark |
| 等於 `endRecapOffsetMs` | 自動跳過前情提要 | 讀前情提要的位置（`metadata` 的 `skipMarkers.recap`，或 GraphQL），換集時從這裡開始 |
| 等於 `endCreditOffsetMs` | 自動跳過片頭 | 讀片頭的位置，換集時從這裡開始 |
| 等於 `seamlessStart` | 銜接位置 | 讀 `postplay` 的銜接資料 |
| 都不相等 | 不能判斷 | triage 再查 |

同一次觀察順便記錄的倒數比較：倒數出現的位置（第 3 項）和 `creditsOffset`、`logicalEndOffsetSec` 的差（REQ-UX-031，pm 的登錄）。
