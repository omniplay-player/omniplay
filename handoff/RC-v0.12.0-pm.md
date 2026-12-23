# pm → qa、platform、lead：v0.12.0 的 rc 驗收（2026-12-23）

## 1. 切線與 rc

- `release/v0.12.0` 從 main `f0e67469` 切線，沒有排除的任務。
- `v0.12.0-rc.1` 的報告：`docs/releases/v0.12.0-rc.1.md`（2d2b500d），build／test PASS（1155 passed，0 failed）。`omniplay-rc` 指向 v0.12.0-rc.1。
- promote 檢查 `docs/releases/next.md` 已切線表 0.12.0 列的 2 個任務。
- 0.13.0 的任務在切線後合併到 main，不進 `release/v0.12.0`。

## 2. 每個任務都要有 rc.1 的版本行

`tools/release.py promote` 對 2 個任務都檢查 `docs/qa/<ID>.md` 有 `**版本：** v0.12.0-rc.1`。

1. 執行檔用 `~/.local/bin/omniplay-rc`。先確認它指向 v0.12.0-rc.1。
2. 工具與測試在 `release/v0.12.0` 的暫時 worktree 執行，不在主 tree 的 main 執行。
3. 視窗一律用 `tools/headless.sh`。`--fake` 的執行設暫時的 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`。
4. 本版不用服務的租約。

| 任務 | issue | 項目 |
|---|---|---|
| TD-MERGE-DEBUG-TEST | #490 | 已判定 Done。在 release 分支跑 `tools/test_issue.py`，確認 `.github/workflows/build.yml` 的 linux job 有 debug 的 `cargo test --locked`，加版本行 |
| DEF-HOVERCARD-META | #496 | 照 REQ-UX-004 的 DEF-HOVERCARD-META 驗收（決定 154 與補充，sa 783e7431），用 `omniplay-rc` 與假資料：影集的截圖有分級與「2 季」，電影有分級與長度；Disney+ 假資料有 2 個類型時有 2 個類型標籤，Netflix 不檢查類型；每部片第 1 次展開多 1 次 `details`、沒有 `detail_more`，再展開同一部片沒有新的 `details`；滑鼠經過 5 張卡片、每張不到 0.3 秒，沒有 `details`；拿掉分級時其他項照常、沒有空白 |

## 3. pm 的判定

- TD-MERGE-DEBUG-TEST 已判定 Done，不重判，有版本行就好。
- DEF-HOVERCARD-META 依第 2 節的結果判定 Done 或 Redo。
- rc.1 的實測 FAIL 時，pm 判定 Redo，lead 派修正。修正先進 main，再 pick 到 `release/v0.12.0`，出 rc.2。
- 所有報告有版本行後，pm 寫 changelog 的 v0.12.0 段落，交 platform promote。

## 4. 進度

- 2026-12-23 切線與 rc.1 完成（platform）。
- 2026-12-23 qa：TD-MERGE-DEBUG-TEST 有 rc.1 版本行；DEF-HOVERCARD-META 假資料 PASS（91ac1a84），判定 Done。2 個任務都 Done。changelog 寫好 v0.12.0 段落，請 platform promote（`wt/lead-build/promote-0120-pm-platform.md`）。
- 2026-12-23 platform promote 完成：tag v0.12.0 打在 `f0e67469`（同 rc.1），main push 到 d2683327，https://github.com/wusung/omniplay/releases/tag/v0.12.0。本計畫結束。
