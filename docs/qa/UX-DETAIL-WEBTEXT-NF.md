# qa 報告：UX-DETAIL-WEBTEXT-NF

- **Issue：** #485（PR #487）
- **合併 commit：** `2ce2f4de`（0.11.0）
- **版本：** v0.11.0-rc.1（`cb34ccc1`）
- **日期：** 2026-12-23
- **需求：** REQ-UX-013 的季名規則（lead 決定 152，qa `docs/qa/NF-OBS-SN143.md` 第 64b 項）。
- **判定：** PASS

## 方式

- 執行檔：
  - 新版：`~/.local/bin/omniplay-rc`，指向 v0.11.0-rc.1。
  - 舊版：qa 用 `git archive` 從 `b2af9aa0`（0.10.0 的任務）建的執行檔。它沒有本任務的改動。
  - 合併後的 `05545e63` 也用 qa 自建的執行檔跑過。qa 只看了 1 季、季名空字串的截圖，顯示片名。`05545e63` 到 `cb34ccc1` 之間 `src/` 沒有改動。
- `browse --fake`，假資料是 `tests/fixtures/browse` 的複本，只改 `titles-ux-details.json` 的 2 部片：
  - 89204「詳細頁測試影集 只有 1 季」：第 1 季的 `short_name` 改成空字串。
  - 89203「詳細頁測試影集 看到第 3 集」（2 季）：第 1 季的 `short_name` 改成「特別篇」，第 2 季改成空字串。
- 有季名的 1 季片：用原本的假資料（89204 的季名是「範例影集」）。
- 每次用暫時的 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME`、`XDG_STATE_HOME`，加 `tools/headless.sh`，視窗 1280×1080。
- 操作：搜尋片名，開詳細頁，截圖。2 季片再按 `→` 換到第 2 季，再截 1 次圖。截圖看完就刪除，不進 repo。

## 結果

「集數」標題列右邊的文字：

| 情況 | rc.1 | 舊版 | 條件 |
|---|---|---|---|
| 1 季，季名是空字串（89204） | 「詳細頁測試影集 只有 1 季」（片名），不是選單 | 「第 1 季」 | PASS |
| 2 季，第 1 季有季名（89203） | 季選單「特別篇」 | 季選單「特別篇」 | PASS |
| 2 季，第 2 季沒有季名（89203，按 `→`） | 季選單「第 2 季」 | 季選單「第 2 季」 | PASS |
| 1 季，有季名（原本的 89204） | 「範例影集」 | 「範例影集」 | PASS |

- 6 次執行都是結束碼 0，log 沒有 `panic`，沒有腳本錯誤。
- layout 行：89204 是 `season=name`，89203 是 `season=menu`，新舊版相同。
- Netflix 與 Disney+ 用同一個函式：`src/browse_details.rs` 的 `season_name(d, i)`。詳細頁的季名、季選單與播放畫面的選集面板都呼叫它，函式中沒有依服務分支的程式。qa 只讀了程式碼，沒有用 Disney+ 的資料實測。
- 單元測試 `season_name_from_data` 與 `play_episodes_single_season_title`：在 rc.1 的整批測試中通過（`docs/releases/v0.11.0-rc.1.md`，1150 passed，0 failed）。

## 沒有做的項目

- 選做的「我獨自升級」Netflix 實測：本版不用租約（pm 計畫第 2 節第 4 點），沒有做。網頁版的值見 `docs/qa/NF-OBS-SN143.md` 第 64b 項：`title` 是「我獨自升級」，omniplay 讀到的 `shortName` 是空字串。[推論] 依本規則，詳細頁顯示片名。qa 沒有實測。
