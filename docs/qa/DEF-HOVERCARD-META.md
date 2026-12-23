# qa 報告：DEF-HOVERCARD-META

- **Issue：** #496（PR #497）
- **合併 commit：** `6d38489d`（0.12.0）。測試報告 commit `75dd389f`。
- **版本：** v0.12.0-rc.1（`f0e67469`）
- **日期：** 2026-12-23
- **判定：** PASS（假資料）。Netflix 與 Disney+ 的實際資料沒有驗證，本版不用租約（`handoff/RC-v0.12.0-pm.md`）。

## 方式

- 執行檔：`~/.local/bin/omniplay-rc`，指向 v0.12.0-rc.1。`f0e67469` 和 `6d38489d` 的 `src`、`tests`、`cdm`、`Cargo.*`、`build.rs` 相同。
- 對照：合併前的 `3042b5bd`，從固定的 commit 用 `git archive` build。
- 指令：主 tree 的 `tools/headless.sh` 加 `browse --fake tests/fixtures/browse`。每次執行都設暫時的 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME`，加 `NFVIEW_UI_LAYOUT=1` 與 `OMNIPLAY_NO_AUDIO=1`。
- 腳本（`NFVIEW_UI_SCRIPT`）：按 `Enter` 選設定檔，按 9 次 `Down` 到「卡片測試」排（#9）。
  - 快速經過：滑鼠依序停在第 1～5 張卡片，每張 0.2 秒，再移到頂端列的空白處。
  - 展開：滑鼠依序停在第 1～5 張卡片，每張 3 秒後截圖，再移開 1.5 秒。最後再停在第 1 張卡片 1 次。
- 另外 2 次執行：
  - 延遲：`--fake-delay-ms 1500`，停在第 1 張與第 5 張，開始停留後 0.9 秒與 3.9 秒各截 1 張。
  - 失敗：`--fake-fail details:0:600`，停在第 1 張與第 5 張。
- 截圖只看按鈕下面的文字與位置，看完刪除，不進 repo。

## 結果

按鈕下面第 1 行（log 的 `[ui] card facts`，和截圖相同）：

| 卡片 | 合併前 | rc.1 |
|---|---|---|
| 89301 電影 | 「電影　1 小時 30 分鐘」（platform 報告） | `[普遍級]　1 小時 30 分鐘` |
| 89303 影集，4 個類型 | 「影集」（platform 報告） | `[普遍級]　1 季　測試動作・測試懸疑・測試科幻` |
| 89304 電影，1 個類型 | 「電影　1 小時 40 分鐘」（platform 報告） | `[普遍級]　1 小時 40 分鐘　測試喜劇` |
| 89305 影集，沒有分級 | 「影集」（platform 報告） | `1 季` |
| 89302 影集，2 季 | 「影集」（qa 截圖） | `[普遍級]　2 季　測試冒險・測試劇情` |

| 驗收條件（REQ-UX-004 的 DEF-HOVERCARD-META 部分） | 結果 | 判定 |
|---|---|---|
| 影集：有分級與「2 季」，不是只有「影集」 | 89302 的截圖：分級在框內，後面是「2 季」與 2 個類型。合併前的截圖只有「影集」 | PASS |
| 電影：有分級與長度 | 89301 的截圖：分級框與「1 小時 30 分鐘」 | PASS |
| 類型最多 3 個 | 89303 有 4 個類型，只畫 3 個 | PASS |
| 拿掉分級：其他項照常，沒有空白 | 89305 的截圖：「1 季」從行首開始，前面沒有空白 | PASS |
| 第 1 次展開多 1 次 `details`，沒有 `detail_more` | rc.1：`card open start` 6 次，`card details request` 5 次（每部片 1 次），`card current request` 3 次。合併前：`card open start` 6 次，`card current request` 3 次，沒有 `card details`。2 個版本的 log 都沒有 `detailmodal` 或 `detail_more` | PASS |
| 再展開同一部片：沒有新的 `details` | 第 6 次展開 89301，沒有 `card details request`，文字直接是讀到後的內容 | PASS |
| 滑鼠經過 5 張卡片，每張不到 0.3 秒：沒有 `details` | 快速經過的時段（第 14～15 秒）沒有 `card open start`、`card details request`、`card current request` | PASS |
| 讀到前照原本的文字，卡片與按鈕的位置不變 | 延遲的執行：0.9 秒時 89301 是「電影　1 小時 30 分鐘」，89302 是「影集」。1.5 秒後換成讀到的內容。換文字時沒有新的 `[ui] layout card`，卡片是 `341x358`，播放鍵、清單鍵、資訊鍵的位置相同 | PASS |
| 合併前後版面相同 | 主要的執行中，12 行 `[ui] layout card` 在 `3042b5bd` 與 rc.1 完全相同 | PASS |
| 讀取失敗：原本的文字，log 1 行，沒有片名 | 89301 是「電影　1 小時 30 分鐘」，89302 是「影集」。每張卡片 1 行 `card details failed service=netflix id=<id> (catalog: network error (3 retries failed))`。log 沒有片名 | PASS |
| Disney+ 假資料 | 延遲的第 1 次執行停在 Disney+ 的「影集」排第 1 張（假資料的 entity id）。`card details ready service=disney … maturity=yes seasons=2 genres=0`，文字是 `[普遍級]　2 季`。只有 log，沒有截圖 | PASS（只有分級與季數） |
| Disney+ 有 2 個類型時畫 2 個類型標籤 | 沒有驗證。Disney+ 的假資料（`disney-*.json`）沒有類型欄位，設計文件也寫 Disney+ 的 `details` 沒有類型 | 沒有樣本 |

## 沒有驗證的項目

- Netflix 與 Disney+ 的實際資料（驗收條件 6）。本版不用租約。下次有 Netflix 或 Disney+ 租約時，展開 1 部影集與 1 部電影，記錄 `card details ready` 的 `maturity`、`seasons`。
- Disney+ 有類型時的畫法。假資料沒有類型。
- 讀取失敗後，在首頁重新載入前不再讀。這一項只有單元測試 `card_details_failure_and_stale`。
