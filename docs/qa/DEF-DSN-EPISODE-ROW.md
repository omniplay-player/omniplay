# qa 報告：DEF-DSN-EPISODE-ROW

- **Issue：** #455（PR #456）
- **合併 commit：** `0ad43cbc`（0.9.0）
- **版本：** v0.9.0-rc.1（`bda335d7`）
- **執行檔：** `~/.local/bin/omniplay-rc`（32505408 bytes，sha256 開頭 `ee6812bc70649a02`，`--version` 印 `omniplay 0.1.0 (bda335d7)`）。`bda335d7` 包含本任務。
- **日期：** 2026-12-23 08:49～08:56
- **方式：** `handoff/RC-v0.9.0-pm.md` 第 2 節。Disney+ 租約 DEF-DSN-EPISODE-ROW（lead 發，08:46～09:16），08:56 歸還。用 DSN-PROGRESS-READ (6) 的同一個設定檔（第 2 個），開影集「我們的電影」的詳細頁，這部有進度。不播放。單元測試引用 platform 的測試報告 `docs/test-reports/DEF-DSN-EPISODE-ROW.md`。
- **執行環境：** `tools/nflease.py run --service disney -- tools/headless.sh ~/.local/bin/omniplay-rc browse`。設 `OMNIPLAY_NO_AUDIO=1` 與 `NFVIEW_UI_LAYOUT=1`。
- **檢查腳本：** 背景程式在每個 `Enter` 前讀 log。條件：焦點在 Disney+ 搜尋結果的第 1 排，沒有開到 Netflix 的詳細頁，沒有播放的行。不符就結束 omniplay。2 次執行都沒有結束。

## 結果：PASS（`card current` 的條件見下方）

| 條件 | log 或步驟 | 結果 |
|---|---|---|
| 單元測試 (a)～(d) | `details_own_current`、`details_own_current_other_season`、`details_own_current_none`、`details_progress_fixtures` ok（platform 的報告）。合計 1098＋29 passed | PASS |
| `userState` | `[disney] userState status=200 pids=12 states=12 progress=12` | PASS |
| 集名列 | 版面行 `episode=yes`。截圖：「第 1 季第 12 集：第12集」 | PASS |
| 進度行 | `progress=0.293:21 分鐘/72 分鐘`。截圖：進度條與「21 分鐘/72 分鐘」 | PASS |
| 播放鍵 | 截圖：「接續播放」。`play pick season=1 episode=12 id=1a8df11b… resume=true` | PASS |
| `card current` 的 `found` 不是 0 | 2 次都是 `card current ready service=disney ids=1 found=0` | 不符，見下方 |
| 沒有播放 | `play request`、`license request`、`E123`、`Quota` 都是 0 行 | PASS |

- 集名列的集和 DSN-PROGRESS-READ (6) 網頁版的目前這一集相同（第 1 季第 12 集，`1a8df11b`）。
- 進度 21 分鐘：DSN-PROGRESS-READ 在 07:33 播放後，書籤約 1270 秒。1270 ÷ 4324 = 0.294。
- 截圖判讀後刪除，不進 repo。

## `card current` 的條件

- pm 的驗收計畫寫「`card current` 的 `found` 不是 0」。實測 2 次都是 `found=0`。
- 本任務的做法不改 `card current`：
  - 詳細頁自己存下目前這一集（`DetailsState::own_current`）。
  - `card current` 沒有結果時，集名列與進度行改用這一集。
  - 依據是 platform 報告的「改動檔案」一節，與 REQ-DSN-041 (5)：卡片展開時的「目前的集」（`Source::current`）維持現狀。
- 所以 `found=0` 是這個做法的預期結果。畫面上的集名列與進度行都已顯示。
- 這一條要不要改成「集名列與進度行有值」，請 pm 判定。

## 執行

| 次 | 時間 | 內容 |
|---|---|---|
| e1 | 08:49 | 搜尋「我們的電影」，開詳細頁，45 秒後 `Esc`。版面行先是 `progress=- … episode=no`，`userState` 回來後變成 `progress=0.293:21 分鐘/72 分鐘 … episode=yes` |
| e2 | 08:55 | 同 e1，第 20 秒截圖 |

- e1 的第 1 個版面行在 `userState` 回來前印出。v0.8.0-rc.1 在 `userState` 之後沒有新的版面行，一直是 `episode=no`（`docs/qa/DSN-PROGRESS-READ.md`）。
