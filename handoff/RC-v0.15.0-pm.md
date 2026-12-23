# pm → qa、platform、lead：v0.15.0 的 rc 驗收（2026-12-24）

## 1. 切線與 rc

- `release/v0.15.0` 從 main `fc0977db` 切線，沒有排除的任務。
- `v0.15.0-rc.1` 的報告：`docs/releases/v0.15.0-rc.1.md`（9796953e），build／test PASS（1148+31 passed）。`omniplay-rc` 指向 v0.15.0-rc.1。
- promote 檢查 `docs/releases/next.md` 已切線表 0.15.0 列的 1 個任務。
- 0.16.0 的任務（例如 DEF-EP-UNRELEASED）在切線後合併到 main，不進 `release/v0.15.0`。

## 2. 每個任務都要有 rc.1 的版本行

`tools/release.py promote` 檢查 `docs/qa/<ID>.md` 有 `**版本：** v0.15.0-rc.1`。

1. 執行檔用 `~/.local/bin/omniplay-rc`。先確認它指向 v0.15.0-rc.1。
2. 視窗一律用 `tools/headless.sh`。`--fake` 的執行設暫時的 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`。
3. 本版不用服務的租約。

| 任務 | issue | 狀態 | 項目 |
|---|---|---|---|
| UX-KIND-LABEL-NF | #522 | Done | 已用 main `12bccfcb` 假資料驗收（a0a35ad4）。用 `omniplay-rc` 重跑一行試播：Netflix 影集卡片第 1 行寫「節目」，Disney+ 影集仍是「影集」。加版本行 |

## 3. pm 的判定

- UX-KIND-LABEL-NF 已判定 Done，不重判，有版本行就好。
- rc.1 的實測 FAIL 時，pm 判定 Redo，lead 派修正。修正先進 main，再 pick 到 `release/v0.15.0`，出 rc.2。
- 報告有版本行後，pm 寫 changelog 的 v0.15.0 段落，交 platform promote。

## 4. 進度

- 2026-12-24 切線與 rc.1 完成（platform，main `fc0977db`，報告 9796953e）。
- 2026-12-24 qa v0.15.0-rc.1（54bb86a7）：UX-KIND-LABEL-NF PASS，有 rc.1 版本行。changelog 寫好 v0.15.0 段落，請 platform promote（`wt/lead-build/promote-0150-pm-platform.md`）。
- 2026-12-24 platform promote 完成：tag v0.15.0 打在 `fc0977db`（同 rc.1），main ea974301，https://github.com/wusung/omniplay/releases/tag/v0.15.0。本計畫結束。
