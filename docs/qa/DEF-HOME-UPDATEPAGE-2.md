# qa 報告：DEF-HOME-UPDATEPAGE-2

- **Issue：** #676（PR #682）
- **合併 commit：** `0a5b894f`。測試報告 `docs/test-reports/DEF-HOME-UPDATEPAGE-2.md`。
- **執行檔：** main `0a5b894f`，用 `git archive` 取出後在本機 build（帳號實測，決定 191）。
- **日期：** 2026-12-24
- **判定：** PASS。驗收條件 5：回首頁時 log 有形狀 log 與 `skipped=` 的行，`result=unchanged`。條件 1～4、6 依 CI 與 platform 的測試報告。

## 方式

- 租約：DEF-HOME-UPDATEPAGE-2（Netflix），qa 依 6.1 自己領，23:22～23:35。照 lead 核准的 2 段做法（`wt/lead-build` 的申請單，23:30）。
- 第 1 段（不播放）：browse 搜尋 1 個詞，開結果的詳細頁，只看 log 的 `play pick` 與 `progress`。執行 2 次，找到第 1 排第 4 張是影集 `81036559`：詳細頁 `progress=-`，`play pick season=1 episode=1 id=81094026 resume=false`。
- 第 2 段（播放）：同樣的搜尋與按鍵，t=18 開詳細頁，播放鍵排在 t=27。監看比對 `play pick` 的 id，不同或 t=25 還沒有就停止 browse 程序本身。
  - 監看在 t=18.409 讀到 `id=81094026 resume=false`，和第 1 段相同，沒有停止。
- 播約 35 秒，按 `Esc` 回詳細頁，再按 2 次 `Esc` 回首頁。

## 結果

| 驗收條件 | 結果 | 判定 |
|---|---|---|
| 5. 播 1 集後回首頁：`result=ok`，或有形狀 log 與 `skipped=` 的行 | 播放結束後依序印 `[nfpage] sections=0 skipped=0`、`[nfpage] modifiedPage.sections type=missing elements=0`、`[netflix] page update event=exit-player result=unchanged` | PASS |
| 播放與釋放 | `start position=0 ok`，`stop position=30 ok`，`play end … via=Esc license released release_ms=379`。沒有 E123 | PASS |
| 4. log 不印值 | `[nfpage]` 的 2 行只有數量與型別 | PASS |
| 1～3、6 | 依 CI（linux、arch、regress-index、windows SUCCESS）與 platform 的測試報告（lib 1425 passed） | PASS |

- 首頁進度：`[netflix] home progress local pos=31 watched=0 row=inserted`。
- 播後的書籤：`81094026` 約 30 秒。之後的正片實測不選這集。

## 其他

- 這次的回應沒有 `modifiedPage.sections`（`type=missing`），所以是 `unchanged`。rc.4 重現的 `parse:modifiedPage.sections` 這次沒有出現，解析失敗時的形狀 log（每個元素的鍵名與型別）沒有實際看到。
- 形狀 log 在沒有失敗（`unchanged`）時也印了 1 行。驗收條件 1 寫「解析失敗時印」，這裡多印 1 行。只記錄，不判定。
- 同一段時間 23:13 的第 1 次嘗試播到別的片（`82172710`，帳號原有的進度 885 秒變成 911 秒）。原因是監看停錯程序。lead 決定書籤不回復（申請單的「lead 決定（23:20）」）。那次沒有回首頁，沒有驗收結果。
