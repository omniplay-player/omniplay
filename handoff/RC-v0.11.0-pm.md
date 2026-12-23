# pm → qa、platform、lead：v0.11.0 的 rc 驗收（2026-12-23）

## 1. 切線與 rc

- `release/v0.11.0` 從 main `cb34ccc1` 切線，沒有排除的任務。
- `v0.11.0-rc.1` 的報告：`docs/releases/v0.11.0-rc.1.md`（e6a2ffad），build／test PASS（1150 passed，0 failed）。`omniplay-rc` 指向 v0.11.0-rc.1。
- promote 檢查 `docs/releases/next.md` 已切線表 0.11.0 列的 11 個任務。
- 0.12.0 的任務（TD-MERGE-DEBUG-TEST）在切線後合併到 main，不進 `release/v0.11.0`。

## 2. 每個任務都要有 rc.1 的版本行

`tools/release.py promote` 對 11 個任務都檢查 `docs/qa/<ID>.md` 有 `**版本：** v0.11.0-rc.1`。

1. 執行檔用 `~/.local/bin/omniplay-rc`。先確認它指向 v0.11.0-rc.1。
2. 工具與測試在 `release/v0.11.0` 的暫時 worktree 執行，不在主 tree 的 main 執行。
3. 視窗一律用 `tools/headless.sh`。`--fake` 的執行設暫時的 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`。
4. 本版不用服務的租約。真的向 Netflix 送請求的項目（T3-P、選做的「我獨自升級」）不在本計畫。
5. Windows 的項目由 win-lead 在 home 做。本機不能做時，引用 issue 中 win-lead 或 home swe 的紀錄，寫明電腦是 home 與 commit。引用的 commit 和 `cb34ccc1` 之間 Windows 程式有改時，通知 lead 請 win-lead 重跑。

| 任務 | issue | 項目 |
|---|---|---|
| TD-ISSUE-WINPATH | #466 | 已判定 Done。在 release 分支跑 `tools/test_issue.py`，加版本行 |
| TD-HOOKS-PS-EDGE | #470 | 已判定 Done。在 release 分支跑 `tools/hooks/` 的測試，加版本行 |
| DEF-WIN-HOOKS | #465 | 判定保留。Linux：在 release 分支跑 hook 測試。home：win-lead 確認 4 個 hook 會執行、沒有租約時播放指令被擋（不真的播放）、cp950 的中文正確、單獨的 CR 加播放指令被擋。lead 請 win-lead 做 |
| TD-NFLEASE-WIN | #469 | Linux：在 release 分支跑 `tools/test_nflease.py`。Windows：照 #469 的驗收條件，引用 home 的紀錄。真的播放不在本計畫（在 X1-WIN-T3P） |
| X1-WIN-T3P-PROBE | #471 | Linux：rc.1 的 build 與 test 通過（引用 e6a2ffad）。Windows：照 #471 與 REQ-XPL-033 中不用送請求的項目（含 `CTRL_BREAK` 的 (5a)～(5e) 中可以用 `--fake` 驗的項目），引用 home 的紀錄。要送 license 請求的項目移到 X1-WIN-T3P |
| X1-WIN-T3P-ERRBODY | #479 | 在 release 分支跑 `msl` 的單元測試：license 錯誤保留到 2000 字、遮蔽在截斷之前；其他請求的錯誤訊息不變 |
| DEF-WIN-TEST-LOGO | #462 | Linux：`hero_logo_box` 測試通過。Windows：引用 home 的紀錄 |
| TD-ISSUE-UTF8 | #481 | Linux：在 release 分支跑 `tools/test_issue.py`。Windows：沒設 `PYTHONUTF8` 時讀中文，引用 home 的紀錄 |
| TD-GITATTRIBUTES | #480 | 用 `core.autocrlf=true` 從 `release/v0.11.0` 做 1 份暫時的 clone：`git ls-files --eol` 沒有 `w/crlf`。用完刪掉 |
| UX-DETAIL-WEBTEXT-NF | #485 | REQ-UX-013 的假資料驗收：1 季、季名空字串時顯示片名；2 季、第 2 季沒有季名時顯示「第 2 季」，第 1 季顯示假資料的季名；有季名時顯示季名。用 `omniplay-rc` 與 `tools/headless.sh` 截圖 |
| DEF-TEST-PROGRESSBAR | #488 | 在 release 分支連跑 `player_bar::tests::progress_bar_left_button_only` 10 次，release 與 debug 各 10 次，都通過 |

## 3. pm 的判定

- 已判定 Done 的 2 個任務不重判，有版本行就好。
- 其他 9 個任務依第 2 節的結果判定 Done 或 Redo。
- rc.1 的實測 FAIL 時，pm 判定 Redo，lead 派修正。修正先進 main，再 pick 到 `release/v0.11.0`，出 rc.2。
- 所有報告有版本行後，pm 寫 changelog 的 v0.11.0 段落，交 platform promote。

## 4. 進度

- 2026-12-23 切線與 rc.1 完成（platform）。
- 2026-12-23 qa a3f46626（`wt/lead-build/qa-rc0110.md`）：11 份報告都有 rc.1 版本行。Linux 範圍都 PASS。X1-WIN-T3P-ERRBODY、TD-GITATTRIBUTES、UX-DETAIL-WEBTEXT-NF、DEF-TEST-PROGRESSBAR 判定 Done。DEF-WIN-HOOKS、TD-NFLEASE-WIN、X1-WIN-T3P-PROBE、DEF-WIN-TEST-LOGO、TD-ISSUE-UTF8 判定保留，等 win-lead 的 home 結果（`wt/lead-build/rc0110-home-qa.md`）。結果回來、qa 補上 Windows 節後，pm 判定這 5 個，再寫 changelog、交 platform promote。
- 2026-12-23 qa ba40725b（`wt/lead-build/qa-rc0110-home.md`）：5 份報告補上 win-lead 的 home 結果，都 PASS。5 個任務判定 Done，11 個任務都 Done。changelog 寫好 v0.11.0 段落，請 platform promote（`wt/lead-build/promote-0110-pm-platform.md`）。
- 2026-12-23 platform promote 完成：tag v0.11.0 打在 `cb34ccc1`（同 rc.1），main push 到 d8fdef44，https://github.com/wusung/omniplay/releases/tag/v0.11.0。本計畫結束。
