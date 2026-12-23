# pm → qa、platform、lead：v0.10.0 的 rc 驗收（2026-12-23）

## 1. 切線與 rc

- `release/v0.10.0` 從 main `0549f868` 切線，沒有排除的任務。
- `v0.10.0-rc.1` 的報告：`docs/releases/v0.10.0-rc.1.md`（main 4832b549），build／test PASS（1133 passed）。`omniplay-rc` 指向 v0.10.0-rc.1。
- promote 檢查 `docs/releases/next.md` 已切線表 0.10.0 列的 4 個任務。
- 0.11.0 的任務在切線後合併到 main，不進 `release/v0.10.0`。

## 2. 每個任務都要有 rc.1 的版本行

`tools/release.py promote` 對 4 個任務都檢查 `docs/qa/<ID>.md` 有 `**版本：** v0.10.0-rc.1`。

1. 用 `~/.local/bin/omniplay-rc` 實測。先確認它指向 v0.10.0-rc.1。
2. 視窗一律用 `tools/headless.sh`。`--fake` 的執行設暫時的 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`。
3. 本版不用服務的租約。

| 任務 | 項目 |
|---|---|
| DEF-EPISODE-ROW-STALE | 已判定 Done。用 rc.1 重跑 1 次假資料的 (a)。Disney+ 帳號的結果引用 9356e23a（main `b2af9aa0`，rc 包含這段程式） |
| TD-USAGE-DSN-PROGRESS | 已判定 Done。新建 `docs/qa/TD-USAGE-DSN-PROGRESS.md`：確認 `release/v0.10.0` 的 `docs/usage.md` 有新的 Disney+ 進度句子，引用 02fb9941 |
| UX-WIN-CDM-ERROR | 已判定 Done。Linux：用 rc.1 跑 1 次 `browse --fake` 的播放、`Esc`、`Q`。Windows：確認 `33c61dff` 和 `0549f868` 之間 Windows 錯誤畫面的程式沒有改，就引用 home 的 (7a)～(7d)（ddf34a7e）；有改時通知 lead 請 win-lead 重跑 |
| X1-WIN-SL3000 | 還沒判定。照 lead 在 #461 的指示：Linux 端確認 build、test 照常通過，文件已合併；Windows 端的 SL3000（`--no-audio`）結果引用 win-lead 在 #461 的紀錄，寫明電腦是 home |

## 3. pm 的判定

- 已判定 Done 的 3 個任務不重判，有版本行就好。
- X1-WIN-SL3000：依第 2 節的結果判定 Done 或 Redo。
- rc.1 的實測 FAIL 時，pm 判定 Redo，lead 派修正。修正先進 main，再 pick 到 `release/v0.10.0`，出 rc.2。
- 所有報告有版本行後，pm 寫 changelog 的 v0.10.0 段落，交 platform promote。

## 4. 進度

- 2026-12-23 切線與 rc.1 完成（platform）。
- 2026-12-23 qa 12740504（`wt/lead-build/qa-rc0100.md`）：4 個任務 PASS，都有 rc.1 版本行。X1-WIN-SL3000 判定 Done。changelog 寫好 v0.10.0 段落，請 platform promote。
- 2026-12-23 platform promote 完成：tag v0.10.0 打在 `0549f868`（同 rc.1），main push 到 243d4966，https://github.com/wusung/omniplay/releases/tag/v0.10.0。本計畫結束。
