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

## 6. DEF-NEXT-COUNTDOWN-POS 前提 2：`creditsOffset` 與 `seamlessEnd`

- **交接單：** lead `wt/lead-build/qa-countdown-pos.md`。
- **日期：** 2026-12-17 07:24:56～07:25:03。Netflix 主租約 `DEF-NEXT-START-POS`（07:24:44～07:54），和第 7 節同一個租約。
- **執行檔：** `bc1b69c` 的 release 執行檔（30852976 bytes）。main HEAD `3c8465e` 的 `src`、`Cargo.*` 和它相同。
- **指令：** `omniplay catalog details <集的 id>`，每集 1 次。只記 `credits` 與 `runtime` 的秒數。沒有播放，沒有開網頁版。

| 集 | id | `runtime` | `creditsOffset` | `seamlessEnd`（本文件第 2、4 節） | 差（`creditsOffset` − `seamlessEnd`） |
|---|---|---|---|---|---|
| 第 5 集 | 81697779 | 3931 s | 3653 s | 3653.900 s（`logicalEndOffsetSec` 3653） | −0.900 s |
| 第 6 集 | 81697780 | 3980 s | 3698 s | 3698.778 s（`logicalEndOffsetSec` 3698） | −0.778 s |
| 第 7 集 | 81697781 | 4157 s | 3875 s | 沒有觀察 | 沒有 |

- 第 5、6 集的 `creditsOffset` 等於 `logicalEndOffsetSec`，比 `seamlessEnd` 早不到 1 秒。
- 第 4 節的「`creditsOffset` 這次沒有讀到」是指網頁版的回應。`catalog details` 讀得到。
- 第 7 節的實測：omniplay 的倒數從 3698.028 秒開始（`countdown start pos=3698.028 credits=3698`）。網頁版第 5 集的倒數在 3655.209 秒出現，比 `creditsOffset` 晚 2.2 秒。

## 7. issue #291 驗收 5：換集的開始位置（`bc1b69c`）

- **日期：** 2026-12-17 07:30:49～07:39:48。租約同第 6 節，07:40 歸還。
- **方式：** 主 tree 的 `tools/nflease.py run --` 加 `tools/headless.sh`，`OMNIPLAY_NO_AUDIO=1`。`browse` 搜尋片名，開詳細頁，按 `Enter` 播放。詳細頁開啟時已選好第 6 集（`play pick season=1 episode=6 id=81697780 resume=true`），不用選集。視窗模式。
- **播放前：** `catalog episodes 81697770`（07:24:48）：第 6 集 `bookmark 305s`（網頁版第 5 節留下），第 7 集 `bookmark -`。符合「第 7 集沒有 bookmark」的條件。
- **空跑（07:25，0 個 license）：** 搜尋第 1 筆開的是 `page=details open id=81697769`。

### 7.1 第 1 次播放（07:30:49～07:32:48）：沒有換集，不算數

- 腳本的 `40:seek=3668` 沒有執行：`script: unknown action seek=3668`。`browse` 的腳本沒有 `seek=`，只有 `play` 的腳本有。
- 第 6 集從 bookmark 305 秒播到 393 秒，按 `Q` 結束。`play end id=81697780 via=Q license released`。
- 這次也有 `[catalog] postplay: none (no postplay)`。

### 7.2 第 2 次播放（07:37:49～07:39:48）

改用 `tap=1170,666` 點進度列。

| 時間 | log |
|---|---|
| t=21.666 | `play start position id=81697780 start_s=393 (bookmark)`（第 1 次留下的 bookmark） |
| 第 6 集開始後 | `[catalog] postplay: none (no postplay)` |
| 第 6 集 t=18.375 | `seek via=click target=3670.129 from=410.232` |
| 第 6 集 t=46.483 | `next: countdown start pos=3698.028 credits=3698 secs=5` |
| 第 6 集 t=51.484 | `next: play episode=7 via=countdown unattended=0` |
| t=73.759 | `play end id=81697780 via=next license released` |
| t=73.759 | **`play next start=0 source=zero seamless_ms=-`** |
| t=74.900 | `license request id=81697781`，`next transition end id=81697781 ms=1141 frames=5 details_draws=0 list_draws=0` |
| 第 7 集開始後 | `[catalog] postplay: none (no postplay)`，`[events] start position=0 ok` |
| t=112.425 | `play end id=81697781 via=Q license released` |

| 驗收 5 的項目 | 判定 | 證據 |
|---|---|---|
| log 有 `play next start=<秒> source=seamless` | **FAIL** | `source=zero seamless_ms=-` |
| `start` 等於 `seamless_ms` 進位，而且大於 0 | **FAIL** | `start=0`，沒有 `seamless_ms` |
| 第 7 集第 1 個畫面和 `start` 差 1 秒以內 | 不適用 | `start=0`，`start position=0 ok` |
| 倒數結束自動換集（前提） | PASS | `via=countdown`，換到 81697781 |
| license | PASS | `license ok` 2 次，2 次都有 `license released`。先釋放第 6 集，再請求第 7 集 |
| 轉場 | PASS | 5 格都是 `details_draws=0 list_draws=0` |

- **原因（log 能看到的部分）：** 2 集開始播放後都有 `postplay: none (no postplay)`。依 `src/catalog.rs:982` 與它的測試，這表示 Falcor 回應中 `videos.<id>.postplay` 不存在，或是空的 sentinel。請求本身沒有失敗。所以換集時照規則 (3) 從 0 秒開始。
- 網頁版在第 5 集播到片尾前約 5 分鐘時讀得到 `postplay`（第 2 節）。omniplay 在開始播放時讀。差在請求的時間、路徑或參數，還是帳號狀態，**[不確定]**，交 triage。
- **判定：驗收 5 FAIL。** 換集本身正常，開始位置沒有用銜接位置。

### 7.3 紀錄與帳號

- log 寫檔前遮掉網址。掃描結果：cookie、token、MSL 字串 0 筆，帶參數的網址 0 筆，32 字元十六進位 0 筆。沒有截圖。
- 沒有 E123、Quota、LEASE WARN。
- 帳號的觀看紀錄：第 6 集 305～393 秒、3670～3702 秒，第 7 集 0～35 秒。第 7 集現在有 bookmark，下次重測要用別的集，或先確認 bookmark。
- 原始資料：qa scratchpad 的 `nsp/`（`nsp.sh`、`dry.log`、`play1.log`、`play.log`、`cat.txt`）。本機，沒有 commit。
