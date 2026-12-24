# UX-SKIP-NF：Netflix manifest `timecodeAnnotations[]` 的種類欄位

- 日期：2026-12-24
- 交接單：`wt/lead-build/triage-skip-nf-type.md`（來源：`docs/qa/TD-NF-MANIFEST-LOG.md`）
- 範圍：只讀程式（main）、qa 報告、網頁版公開的 JS。沒有用帳號，沒有送請求，沒有播放，沒有讀登入資料。
- JS 來源：
  - UI：qa 在 2026-12-24 01:40 下載的網頁版 JS（qa scratchpad `rf/js/b5.js`，18.8 MB）。下文的「UI 位移」是這個檔的位元組位移。
  - 播放器核心：同一批的 `rf/js/b2.js`（3.5 MB）。另有 cadmium-playercore 6.0055.939.911 的副本可以對照，結果相同。

## 1. 結論

- 種類的鍵名是 **`type`**，值是小寫字串。網頁版 UI 定義了 5 個值（UI 位移 15553400）：

| 值 | 意思 | 形狀 | 使用者 |
|---|---|---|---|
| `skip_credits` | 片頭（UI 叫 `INTRO`） | 範圍 | 「略過介紹」按鈕 |
| `recap` | 前情提要 | 範圍 | 「略過前情提要」按鈕 |
| `start` | 正片開始點（片頭標誌之後） | 時間點 | 自動播下一集時，從這點開始 |
| `ending` | 正片結束點（片尾字幕開始） | 時間點 | 下一集倒數、片尾 |
| `prefetch` | 預先載入下一部的時間點 | 時間點 | 只有直播會產生 |

- 「略過介紹」用 `type` 等於 `skip_credits` 的那 1 筆（第 3 節）：
  - 出現：位置 > `startOffsetMs`，而且 < `endOffsetMs` − 1500 ms。
  - 按下：跳到 `endOffsetMs`。
  - 前 6 秒一定顯示。6 秒後只在控制列顯示時顯示。
- 2 個時間點的意思 **[推論]**：
  - 5025 ms 是 `start`：Netflix 開頭標誌結束的位置。
  - 3194503 ms 是 `ending`：片尾字幕開始的位置，離片尾 190 秒。
  - 範圍 275985～324887 ms 是 `skip_credits`（片頭）。《怪奇物語》每集先有開場戲，再進片頭，4 分 36 秒符合。也可能是 `recap`。
- 這 3 筆的 `type` 值沒有印出，對應關係是推論。**要再印 1 次 log**（第 5 節）。

## 2. 種類欄位的鍵名

- 播放器核心把 manifest 的 `timecodeAnnotations` 整個交給 UI，每筆的鍵是 `startOffsetMs`、`endOffsetMs`、`type`。
  - cadmium 的 manifest 欄位對應表：`timecodeAnnotations: ["timecodeAnnotations", {endOffsetMs, startOffsetMs, type}]`（cadmium-playercore 6.0055.939.911，`ManifestSchemaMapper` 514～518 行）。
  - `b2.js`：`this.timecodes=[...t.timecodeAnnotations||[]]`，再用 `timecodesUpdated` 事件交給 UI。
- UI 收到事件後存成 `playbackState.timecodes`（UI 位移 15378816），讀取函式依 `type` 取第 1 筆（UI 位移 15564300）：
  - `ending`、`prefetch`、`recap`、`skip_credits`、`start` 各有 1 個讀取函式。
- nfmanifest 沒有印出 `type` 的原因：
  - 鍵名 `type` 不含 `KEYS` 中的任何片段（`src/nf_manifest_shape.rs` 14 行）。
  - 就算鍵名符合，字串值也只在 `audioTrackId`、`defaultTrack` 時印出（`src/nf_manifest_shape.rs` 30～33、85～98 行）。

## 3. 網頁版「略過介紹」按鈕

`buildSkipContentState`（UI 位移 7830182）：

```
skip = 取 type 是 skip_credits 的 1 筆
recap = 取 type 是 recap 的 1 筆
位置 > skip.startOffsetMs 且 位置 < skip.endOffsetMs - 1500 → 按鈕「略過介紹」，跳到 skip.endOffsetMs
否則 位置 > recap.startOffsetMs 且 位置 < recap.endOffsetMs - 1500 → 按鈕「略過前情提要」，跳到 recap.endOffsetMs
否則 → 不顯示
```

- 2 筆同時符合時，片頭優先。
- 按鈕的 `data-uia`：`player-skip-intro`、`player-skip-recap`（UI 位移 7917509～7918026）。UI 內部的種類代碼：`INTRO` 是 `credit`，`RECAP` 是 `recap`（UI 位移 15575900）。這是 UI 自己的代碼，不是 manifest 的值。
- 顯示規則（UI 位移 7755300、7798600）：
  - 進入範圍時顯示。顯示滿 `skipContentDisplayDurationMS`（6000 ms，UI 位移 7639900）後，只在控制列顯示時顯示。
  - 離開範圍時隱藏，並重設 6 秒的計時。
  - 按下後：畫面淡出，500 ms 後跳到 `endOffsetMs`。跳完之前不再顯示。
- 和 omniplay 現在的按鈕（`src/player_skip.rs`）比較：
  - omniplay 在 `[start, end)` 內顯示。網頁版在 `(start, end − 1.5 秒)` 內顯示。
  - omniplay 一直顯示。網頁版 6 秒後只在控制列顯示時顯示。
  - omniplay 沒有「略過前情提要」。

## 4. 時間點的意思

- `start`：自動播下一集時，下一集從這個點開始（`b2.js`，`t.type===\`start\`` 設定 `startPts`，也寫入書籤）。cadmium 把一集分成 `ident`（0 到 `start`）、`main`、`credits`（`ending` 到片尾）3 段（cadmium `Module_88574` 46～48 行）。
- `ending`：正片結束點。UI 用它的 `startOffsetMs` 當片尾的開始，給下一集倒數用。沒有這筆時用片長（UI 位移 15564300 的 `ew`）。播放器核心也用它設定 `logicalEnd`。
- `prefetch`：只在直播時由播放器自己加入，manifest 中的一般影片不會有 **[推論]**。
- 時間點的 `startOffsetMs` 等於 `endOffsetMs`。直播的程式加入時間點時也這樣寫（`b2.js` 與 cadmium `VideoPlayer.js` 707～714 行）。

## 5. 要再印 1 次 log

nfmanifest 放寬的規則（只動 `src/nf_manifest_shape.rs`）：

1. 路徑在 `timecodeAnnotations[]` 底下（路徑以 `timecodeAnnotations[].` 開頭）的鍵，不看 `KEYS`，全部印出鍵名與型別。
2. 這些鍵的字串值，符合 `safe_id`（`[A-Za-z0-9:;._-]`，80 字以內）時印原值，否則印 `value=?`。數字照舊印原值。
3. 其他路徑的規則不變。上限 40 行不變。

- 一部片約 3～4 筆，每筆 3 行，不會超過上限。
- 預期結果：每筆多 1 行 `key=timecodeAnnotations[].type type=string value=<值>`。
- qa 實測時另外記：
  - 同一集 Falcor 的 `creditsOffset`（`omniplay catalog` 的集資料）和 `ending` 是否相同（只記相同或相差幾秒）。
  - 再選 1 部有前情提要的集（第 2 集以後、片頭前有「前情提要」的影集），確認有 `recap`。

## 6. 給 UX-SKIP-NF 的實作建議

- `intro_s` 用 `type` 是 `skip_credits` 的那筆：`(startOffsetMs, endOffsetMs)` 換成秒。
- 沒有這筆時不顯示按鈕。不用時間點，也不用其他筆猜。
- `recap` 是否也做按鈕，由 pm 決定。做的話照第 3 節的優先順序。
- 顯示範圍是否照網頁版改成 `end − 1.5 秒`，以及 6 秒後隱藏，由 sa 決定，寫進 REQ-UX-030。
- 第 5 節的 log 確認值以前，不要合併依賴 `skip_credits` 的程式。
