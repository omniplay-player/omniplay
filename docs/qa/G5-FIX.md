# qa 報告：G5-FIX

- **交接單：** `handoff/G5-FIX.md`（合併 commit `a5384f8`）

## v0.2.0-rc.2 重測

- **版本：** v0.2.0-rc.3（`0eea37a`）。沿用 v0.2.0-rc.2 的結果，rc.3 的差異只有 nfplay。下表的結果是 v0.2.0-rc.2（`e66788a`）的執行檔測得（pm 決定，`handoff/KICKOFF-pm.md`）
- **執行檔：** `~/.local/bin/nfview-rc`（`/home/foxdie/.local/opt/nfplay/v0.2.0-rc.2/nfview`）
- **日期：** 2026-12-14 17:21～17:23
- **執行環境：** 主 tree 的 `tools/headless.sh`，聲音送 `nfnull`。load 約 11。
- **結論：** PASS（條件 1、2、3、5、6）。條件 4、7 是原始碼項目。

| 項目 | 結果 | 證據 |
|---|---|---|
| 1 開播前暫停 | PASS | 0.803 s 按空白鍵，6.509 s 恢復。暫停期間 4 s 量測：`cpu_avg=1.4%`（< 3%）。恢復後 `dropped=0 (0.00%)` |
| 2 字幕下載失敗 | PASS | 選 `xx` 後 `load failed via=request`，`subtitles=zh-Hant via=load-failed (menu restored; notice shown)`，`notice: 字幕 xx 載入失敗`。舊字幕 zh-Hant 保留 |
| 3 11 MiB 的 `--subs` | PASS | 11534336 bytes 的檔案：rc=1，stderr 印出檔案大小與上限 |
| 5 字幕清單延遲 6 s | PASS | `NFVIEW_SUBS_LIST_DELAY_MS` 6000 ms。第 1 個畫面 0.692 s。選單先顯示「載入中」，6.060 s 列出 10 種語言 |
| 6 回歸 `test-play 60 --subs` | PASS | rc=0，`dropped=0 (0.00%)`，`p95\|err\|=0.9ms`，`frames=8/8`，`nonmono=0` |

- 原始碼項目：主 tree `1d35ffc` 的 `cargo test` 是 `260 passed; 0 failed; 1 ignored`。
- 原始資料：`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/rc022/`（本機，沒有 commit）。
