# pm → qa、platform、lead：v0.14.0 的 rc 驗收（2026-12-24）

## 1. 切線與 rc

- `release/v0.14.0` 從 main `8c028fb5` 切線，沒有排除的任務。
- `v0.14.0-rc.1` 的報告：`docs/releases/v0.14.0-rc.1.md`（065a7ff5），build／test PASS（1147+31 passed）。`omniplay-rc` 指向 v0.14.0-rc.1。
- promote 檢查 `docs/releases/next.md` 已切線表 0.14.0 列的 4 個任務。
- rc 報告的合併紀錄也列了 DEF-WHEEL-SLOW、DEF-NF-PROFSW-PATH-redo。這 2 個已隨 v0.13.0 出版，不驗收。
- 0.15.0 的任務在切線後合併到 main，不進 `release/v0.14.0`。

## 2. 每個任務都要有 rc.1 的版本行

`tools/release.py promote` 對 4 個任務都檢查 `docs/qa/<ID>.md` 有 `**版本：** v0.14.0-rc.1`。

1. 執行檔用 `~/.local/bin/omniplay-rc`。先確認它指向 v0.14.0-rc.1。
2. 工具與測試在 `release/v0.14.0` 的暫時 worktree 執行，不在主 tree 的 main 執行。
3. 視窗一律用 `tools/headless.sh`。`--fake` 的執行設暫時的 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`。
4. Netflix 的租約只在需要時申請。UX-MYLIST-NF 已用 main 實測，不再改帳號的清單。

| 任務 | issue | 狀態 | 項目 |
|---|---|---|---|
| UX-MYLIST-NF | #510 | Done | 已用 main `58889d0e` 租約實測（99ca60eb）。在 rc.1 用假資料或不改清單的方式重跑一行試播（開詳細頁，「＋」按鈕狀態正確），加版本行 |
| UX-HOVERCARD-NF | #514 | Merged | 照 REQ-UX-004（決定 157）：Netflix 卡片展開第 1 行種類、分級、季數或片長；第 2 行 3 個類型；沒有介紹；有進度的影集顯示目前集與進度；資料來自展開時的 `DetailModal`。假資料為主；用租約時只開首頁、不播放 |
| TD-WIN-TOOLFIX2 | #503 | Merged | 在 release 分支跑相關測試：CI linux job `fetch-depth: 0` 後 2 個相容性測試實際執行；`patrol.py` 在 Windows 停用卡住測試的檢查並印出原因；hook 與 `nflease.py` 認 `NF_ROLES_FILE`。Windows 由 win-lead 確認 |
| TD-HOOK-REPO-NAME | #518 | Merged | 在 release 分支跑 hook 測試：`gh` 帶 repo 參數與含它的組合指令放行；沒有 `headless.sh` 字首而真的執行播放器的 play 或 browse 仍然擋下。PowerShell 部分由 win-lead 確認 |

## 3. pm 的判定

- 已 Done 的任務不重判，有版本行就好。
- 其他任務依第 2 節的結果判定 Done 或 Redo。
- rc.1 的實測 FAIL 時，pm 判定 Redo，lead 派修正。修正先進 main，再 pick 到 `release/v0.14.0`，出 rc.2。
- 所有報告有版本行後，pm 寫 changelog 的 v0.14.0 段落，交 platform promote。

## 4. 進度

- 2026-12-24 切線與 rc.1 完成（platform，main `8c028fb5`，報告 065a7ff5）。pm 從 rc 報告得知，記錄切線。
- 2026-12-24 qa v0.14.0-rc.1（b856adc2，`wt/lead-build/qa-rc0140-rc1.md`）：4 個 PASS，都有 rc.1 版本行。pm 判定 UX-HOVERCARD-NF、TD-WIN-TOOLFIX2、TD-HOOK-REPO-NAME Done（UX-MYLIST-NF 先前已 Done）。changelog 寫好 v0.14.0 段落，請 platform promote（`wt/lead-build/promote-0140-pm-platform.md`）。
- 2026-12-24 platform promote 完成：tag v0.14.0 打在 `8c028fb5`（同 rc.1），main 64458d3d，https://github.com/wusung/omniplay/releases/tag/v0.14.0。本計畫結束。
