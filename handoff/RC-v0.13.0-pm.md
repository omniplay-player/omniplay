# pm → qa、platform、lead：v0.13.0 的 rc 驗收（2026-12-24）

## 1. 切線與 rc

- `release/v0.13.0` 從 main `e17f1cf9` 切線，沒有排除的任務。
- `v0.13.0-rc.1` 的報告：`docs/releases/v0.13.0-rc.1.md`（78269424），build／test PASS（1132+30 passed）。rc.1 時 `omniplay-rc` 指向 v0.13.0-rc.1。
- `v0.13.0-rc.2` 的報告：`docs/releases/v0.13.0-rc.2.md`（af8feada），`release/v0.13.0` @ `0c4e0dbc`，pick DEF-WHEEL-SLOW（1b4f098f）與 DEF-NF-PROFSW-PATH（ec48c62a），build／test PASS（1140+30 passed）。`omniplay-rc` 指向 v0.13.0-rc.2。
- promote 檢查 `docs/releases/next.md` 已切線表 0.13.0 列的 8 個任務（DEF-WHEEL-SLOW 在切線後加入）。
- 0.14.0 的任務在切線後合併到 main，不進 `release/v0.13.0`。

## 2. rc.2

- DEF-NF-PROFSW-PATH 在 rc.1 判定 Redo（#504）：新路徑不再回 404，但切換到別的設定檔時服務拒絕（回應的 `status` 不是 `success`）。
- lead 安排網頁版觀察（新端點回應的鍵名與 `status` 的值），再派修正。修正先進 main，platform pick 到 `release/v0.13.0`，出 rc.2。
- 修正：swe-243，分支 `DEF-NF-PROFSW-PATH-redo`（#504，決定 158）。platform 步驟：
  1. review PASS 後，照一般流程把 `DEF-NF-PROFSW-PATH-redo` 合併到 main。
  2. 把修正的 commit cherry-pick 到 `release/v0.13.0`。只 pick 本修正與 DEF-WHEEL-SLOW，不 pick 0.14.0 的任務（例如 TD-WIN-TOOLFIX2）。
  3. 執行 `python3 -I tools/release.py rc 0.13.0`，出 `v0.13.0-rc.2`。
  4. 通知 pm 與 qa。
- 沒有本修正，0.13.0 的設定檔切換是壞的。v0.13.0 不用 rc.1 promote，等 rc.2。
- DEF-WHEEL-SLOW（PR #509，切線後 review PASS，使用者回報的缺陷）也進 rc.2：PR #509 照一般流程合併到 main，再 cherry-pick 它的 commit 到 `release/v0.13.0`。2 個修正哪個先合併都可以；2 個都 pick 後才出 rc.2。
- `tools/release.py promote` 檢查最新 rc 的版本行。出 rc.2 後，8 個任務的 `docs/qa/<ID>.md` 都要有 `**版本：** v0.13.0-rc.2`。rc.1 的驗收結果可以沿用，只要在 rc.2 重跑一行試播並加版本行。

## 3. 每個任務的驗收

1. 執行檔用 `~/.local/bin/omniplay-rc`。先確認它指向要驗的 rc。
2. 工具與測試在 `release/v0.13.0` 的暫時 worktree 執行，不在主 tree 的 main 執行。
3. 視窗一律用 `tools/headless.sh`。`--fake` 的執行設暫時的 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`。
4. Netflix 只有 DEF-NF-PROFSW-PATH 要用租約，等修正進 rc.2 後再用。

| 任務 | issue | 狀態 | 項目 |
|---|---|---|---|
| TD-AGENTTAB-CP950 | #492 | Done | 在 release 分支跑 `tools/test_agent_tab.py`，加版本行 |
| TD-ISSUE-VIEW-BODY | #486 | Done | 在 release 分支把 `tools/issue.py view 486` 導向檔案，確認有內文與留言，加版本行 |
| TD-HOOKS-HOME-NOTIFY | #494 | Merged | Linux 已驗（7c3161c7）。在 release 分支跑 hook 的測試，加版本行。Windows 部分由 win-lead 在 home 確認 |
| TD-WIN-CI-IMPL | #498 | Merged | qa 報告還沒提交。確認 CI 的 linux job 跑 Python 測試、windows job 跑 Python 測試與 `cargo test`，加版本行。Windows 由 win-lead 確認 |
| TD-WIN-TOOLFIX | #500 | Merged | qa 報告還沒提交。在 release 分支跑 #474 第 1、2、4、5、6 項相關的測試，加版本行。Windows 由 win-lead 確認 |
| DEF-RELOGIN-DETAIL | #502 | Merged | 照 REQ-MSV-041、042，用 `omniplay-rc` 與 REQ-MSV-040 的注入點：詳細頁、選集、卡片展開、首頁重讀遇到 not logged in 時都開同一個重新登入畫面；重新登入後回到原本的詳細頁並重讀。不用真實帳號 |
| DEF-WHEEL-SLOW | #508 | review PASS | 等 rc.2。照 REQ-UX-068、069（sa be18116e）：整頁滾輪 1 格 120 px、詳細頁 1 格 92 px；從靜止轉 1 格 200 ms 內停下，連續轉多格最後 1 格之後 300 ms 內停下，加速度上限 20000 px/s²；滾輪沒有慣性；觸控板與拖曳的撥動慣性不變 |
| DEF-NF-PROFSW-PATH | #504 | Redo | 等 rc.2。用 1 次租約，切到設定檔 #2，log 有送出切換請求且成功 |

## 4. pm 的判定

- 已 Done 的任務不重判，有版本行就好。
- 其他任務依第 3 節的結果判定 Done 或 Redo。
- 所有任務 Done、所有報告有最新 rc 的版本行後，pm 寫 changelog 的 v0.13.0 段落，交 platform promote。

## 5. 進度

- 2026-12-24 切線與 rc.1 完成（platform，main `e17f1cf9`，報告 78269424）。
- 2026-12-24 DEF-NF-PROFSW-PATH 在 rc.1 前的 main 實測 FAIL，pm 判定 Redo，等修正與 rc.2。
- 2026-12-24 DEF-NF-PROFSW-PATH 重派 swe-243（#504 重開，分支 DEF-NF-PROFSW-PATH-redo，決定 158）。
- 2026-12-24 DEF-WHEEL-SLOW（PR #509）切線後 review PASS，pm 判定 pick 進 0.13.0 的 rc.2。
- 2026-12-24 qa v0.13.0-rc.1（f10d7e65，`wt/lead-build/qa-rc0130.md`）：6 個 PASS，都有 rc.1 版本行。pm 判定 TD-HOOKS-HOME-NOTIFY、TD-WIN-CI-IMPL、TD-WIN-TOOLFIX、DEF-RELOGIN-DETAIL Done（TD-AGENTTAB-CP950、TD-ISSUE-VIEW-BODY 先前已 Done）。DEF-NF-PROFSW-PATH FAIL，等修正與 rc.2；DEF-WHEEL-SLOW 等 rc.2。rc.2 後 8 份報告都要加 rc.2 的版本行。
- 2026-12-24 `next.md` 目標任務行加 DEF-WHEEL-SLOW、DEF-NF-PROFSW-PATH，讓 `issue.py merge` 放行（platform 要求）。合併後 platform 用 `tools/release.py pick 0.13.0 <sha>` pick 2 個，再出 rc.2。
- 2026-12-24 rc.2 出版（platform，0c4e0dbc，報告 af8feada）。qa：8 份報告加 `**版本：** v0.13.0-rc.2`；DEF-WHEEL-SLOW 照第 3 節實測；DEF-NF-PROFSW-PATH 用 1 次租約實測切到設定檔 #2；其他 6 個沿用 rc.1 結果，在 rc.2 重跑一行試播。
- 2026-12-24 qa v0.13.0-rc.2（bab0e7ad，`wt/lead-build/qa-rc0130-rc2.md`）：8 份報告都有 rc.2 版本行，7 個 PASS。pm 判定 DEF-NF-PROFSW-PATH Done（共 7 個 Done）。DEF-WHEEL-SLOW 詳細頁 FAIL：決定 157 補充 2 改 REQ 不改程式（136 px、250 ms、±3 px），不出 rc.3；pm 判定保留，sa 改 REQ 後 qa 用 rc.2 的結果重新判定，PASS 時 pm 判 Done 並請 platform 用 rc.2 promote。changelog v0.13.0 段落已寫好。
- 2026-12-24 sa 改 REQ-UX-068、069（a5b0220b）。qa 用 rc.2 的量測重新判定 DEF-WHEEL-SLOW PASS（4b3db9e6），pm 判定 Done。8 個任務都 Done，報告都有 rc.2 版本行，changelog 有 v0.13.0 段落（d7eb7fab）。請 platform 用 rc.2 promote（`wt/lead-build/promote-0130-pm-platform.md`）。
- 2026-12-24 platform promote 完成：tag v0.13.0 打在 `0c4e0dbc`（同 rc.2），main push 到 e3273665，https://github.com/wusung/omniplay/releases/tag/v0.13.0。本計畫結束。
