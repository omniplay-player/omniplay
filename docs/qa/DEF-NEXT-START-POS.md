# qa 觀察：DEF-NEXT-START-POS 第 5 節

- **計畫：** `docs/triage/DEF-NEXT-START-POS.md` 第 5 節。併在 G6-SEEK-NFLOW 的 Netflix 租約中做（lead 核准，`wt/lead-build/qa-nflow-plan.md` B 段，回覆 `qa-nflow-reply.md`）。
- **日期：** 2026-12-17 06:02:02～06:07:42。G6-SEEK-NFLOW 的 A 段在 05:56:53 結束（`license released`），間隔 309 秒。
- **租約：** Netflix 主租約 `G6-SEEK-NFLOW`，06:07:57 歸還。
- **瀏覽器：** 9336（無頭，設定檔 #2）。輸入只用 `Page.navigate`。`Runtime.evaluate` 只讀，只把 `<video>.muted` 設為 `true`。
- **記錄：** 回應只在記憶體解析，只寫欄位名稱、數值與片子 id。寫檔前的自我掃描 0 個命中。
- **帳號的觀看紀錄：** 這次播放會留下第 5 集最後約 5 分鐘、第 6 集開頭約 5 分鐘的觀看紀錄（lead 同意）。

## 片子

- 影集 81697769（第 1 季 81697770，12 集）。
- 第 N 集：第 5 集 81697779，`runtime 3931s`。
- 第 N+1 集：第 6 集 81697780，`runtime 3980s`。
- 第 1～4 集已有 bookmark，第 5 集以後沒有。

## 觀察前（omniplay，不播放）

- `omniplay catalog episodes 81697770`（05:58）：第 6 集 `bookmark -`（沒有觀看進度）。第 5 集也是 `bookmark -`。

## 網頁版

- 開 `/watch/81697779?t=3631`。第 1 次讀到 `currentTime` 3632.528，`duration` 3932。
- 每 0.5 秒讀 1 次 `currentTime` 與畫面上的按鈕（`data-uia`）。

### 1. 第 N 集的 `PlayerMetadataData`

來源是 `/graphql` 回應的 `data.entities[0]`（`videoId` 81697779）。

| 欄位 | 值 |
|---|---|
| `startRecapOffsetMs` | 0 |
| `endRecapOffsetMs` | 0 |
| `startCreditOffsetMs` | 0 |
| `endCreditOffsetMs` | 0 |
| `logicalEndOffsetSec` | 3653 |

### 2. 第 N 集的 Falcor `postplay`

來源是 `pathEvaluator` 回應的 `videos.<id>.postplay.value[0]`。

| 欄位 | `currentEpisodeSeamlessData`（第 5 集） | `items[0].actions[0]`（第 6 集 81697780） |
|---|---|---|
| `seamlessStart` | 10 | 5 |
| `seamlessStartMillis` | 10010 | 5922 |
| `seamlessEnd` | 3653 | 3698 |
| `seamlessEndMillis` | 3653900 | 3698778 |
| `seamlessCountdownSeconds` | 5 | 沒有 |

- `postplay` 中名稱含 `seamless` 或 `start` 的欄位：`currentEpisodeSeamlessData`、`seamlessCountdownSeconds`、`seamlessEnd`、`seamlessEndMillis`、`seamlessStart`、`seamlessStartMillis`。沒有其他欄位。

### 3. 倒數按鈕

| `currentTime` | 按鈕 |
|---|---|
| 3655.209 | `watch-credits-seamless-button` 與 `next-episode-seamless-button-draining` 出現 |
| 3660.251 | `next-episode-seamless-button-draining` 消失，`next-episode-seamless-button` 出現 |
| 下 1 次讀取 | 已經換到第 6 集 |

- 每 0.5 秒讀 1 次，所以出現時間的誤差最多 0.5 秒。
- 倒數出現的位置 3655.209 秒。和 `logicalEndOffsetSec`（3653）差 2.2 秒，和 `seamlessEndMillis`（3653.900 秒）差 1.3 秒。`creditsOffset` 這次沒有讀到。
- 倒數約 5 秒（3655.2 到 3660.3），和 `seamlessCountdownSeconds` 5 相同。

### 4. 換到第 N+1 集

- 自動換集。第 1 次讀到的 `currentTime` 是 **6.246**（`videoId` 81697780）。
- 第 6 集的 `PlayerMetadataData`：4 個 `*OffsetMs` 都是 0，`logicalEndOffsetSec` 3698。
- 第 6 集的 `postplay.currentEpisodeSeamlessData`：`seamlessStartMillis` 5922，`seamlessEndMillis` 3698778，`seamlessCountdownSeconds` 5。

### 5. 第 N+1 集的略過按鈕

- 第 6 集從 6.246 秒播到 306.424 秒，「略過介紹」與「略過前情提要」都沒有出現。這段時間的按鈕只有開頭消失的 2 個倒數按鈕。
- 4 個 `*OffsetMs` 都是 0，和沒有出現按鈕一致。

## 判讀表的對照（triage 判讀用）

| 第 N+1 集的開始位置 | 比較的值 | 是否相等 |
|---|---|---|
| 6.246 秒 | 觀察前的 bookmark：沒有 | 不相等 |
| 6.246 秒 | `endRecapOffsetMs`：0 | 不相等 |
| 6.246 秒 | `endCreditOffsetMs`：0 | 不相等 |
| 6.246 秒 | 第 6 集的 `seamlessStartMillis`：5922（5.922 秒） | 相等（差 0.324 秒，讀取間隔 0.5 秒以內） |

- 第 N+1 集從 `seamlessStart` 開始播放（銜接位置）。

## 其他

- 網頁版的 license 請求 2 次，release 請求 5 次（路徑名稱的計數）。結束時開 `about:blank`。
- 這部影集沒有前情提要與片頭的標記。要觀察「略過」按鈕，要用別的影集 **[不確定]**。

## 原始資料

- qa scratchpad 的 `nflow/nextpos.mjs`、`nflow/b.json`、`nflow/b.out`（本機，沒有 commit）。
