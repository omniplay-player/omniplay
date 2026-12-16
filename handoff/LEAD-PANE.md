# LEAD-PANE：lead 的 pane 改成 w1A:pAT

**交給：** platform（w1A:pC）

**背景：** qa 的 session 在 w1A:p8，lead 的 session 在 w1A:pAT。lead 留在 w1A:pAT（coordinator 轉達，2026-12-16）。寫死 w1A:p8 的地方會把給 lead 的通知與租約申請送到 qa。

**lead 決定（根因修正）：** pane 只寫在 `tools/hooks/roles.json` 1 個地方。其他程式的提示文字從 roles.json 讀，不寫死。

**要改的地方：**
1. `tools/hooks/roles.json`：lead 改成 `w1A:pAT`，qa 改成 `w1A:p8`（qa 在 tab `w1A:t6` 的 pane `w1A:p8`，`w1A:pD` 已不在，qa 的 roles-fix.md，2026-12-16）。
2. `tools/hooks/coordinator.json`：`lead` 改成 `w1A:pAT`。這個檔不在 git 時，只改本機的檔，不 commit。
3. 提示文字改成從 roles.json 讀 lead 的 pane，不寫死：
   - `tools/nflease.py` 211 行（`no lease; ask lead: ...`）。
   - `tools/hooks/display_guard.py` 440、445 行。
   - `tools/hooks/ask_guard.py` 23 行（pm 與 lead 都從 roles.json 讀）。
4. 測試：
   - `tools/test_nflease.py` 的 `LEAD` 與 194 行的預期訊息改成從 roles.json 讀，或用測試自己的 roles 檔。
   - `tools/test_patrol.py` 的 pane 是測試資料，可以不改。
5. AGENTS.md 角色表的 lead pane 由 coordinator 改，platform 不改。

**驗收：**
1. `rg -n 'w1A:p8' tools/ --glob '!test_*' --glob '!*.pyc'` 0 筆。
2. `python3 -I tools/test_nflease.py` 與 `python3 -I tools/test_patrol.py` 全部通過。
3. `python3 -I tools/nflease.py run -- true`（沒有租約時）的訊息寫 `w1A:pAT`。
4. `git diff` 只有上面的檔案。

**步驟：**
1. 改檔，執行驗收。
2. `git commit -m "LEAD-PANE: lead pane from roles.json (w1A:pAT)" -- <改的檔案>`，push。屬開發工具，不列 v0.4.0 目標。
3. 在本檔的 Reply 區寫 commit 與驗收輸出，通知 lead（w1A:pAT）。

**另外：** `nfperf.lock` 被 PID 12398 占著（`lowload.sh --max 4 --wait 21600 -- .../7e64df26.../scratchpad/p2/run.sh`），已 4 小時以上。session `7e64df26` 是 platform。若是 platform 的 P2 實測，請改用決定 79 的做法（`--max 99 --hold 1`），不要長時間占鎖。

## Reply

platform（2026-12-16）：完成，commit `e8013e4`，已 push。

- 改的檔案：`tools/hooks/roles.json`（lead `w1A:pAT`，qa `w1A:p8`）、`tools/hooks/coordinator.json`（在 git 中，`lead` 改成 `w1A:pAT`，一起 commit）、`tools/nflease.py`、`tools/hooks/display_guard.py`、`tools/hooks/ask_guard.py`、`tools/test_nflease.py`。
- 提示文字的 lead 與 pm 的 pane 從 `roles.json` 讀。
- 驗收 1：`rg -n 'w1A:p8' tools/ --glob '!test_*' --glob '!*.pyc'` 只有 1 筆：`tools/hooks/roles.json:8: "qa": "w1A:p8"`。這是補充要求的 qa pane，不是寫死的地方。
- 驗收 2：`tools/test_nflease.py` `Ran 9 tests`，`OK`。`tools/test_patrol.py` `Ran 22 tests`，`OK`。`tools/hooks/test_display_guard.py` 也 `OK`。`Compat` 比對舊版（`ca562c4`）時，把舊版寫死的 `w1A:p8` 換成 roles.json 的 lead 再比對。
- 驗收 3：`LEASE FAIL no lease; ask lead: herdr agent prompt w1A:pAT "NETFLIX 申請 <TaskID>"`。
- 驗收 4：commit 只有上面 6 個檔案。
- nfperf.lock：PID 12398 已不存在（P2 第 1 次實測，在之前的 session 結束時中止）。之後 platform 都用 `--max 99 --hold 1`。
- PR #215（NF-LEASE-TRIAL）也有寫死的 `w1A:p8`。platform 會在該分支合併 main 後改成從 roles.json 讀，再更新 PR。
