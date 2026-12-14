# qa 報告：G6-UI-FIX

- **Issue：** issue #23（合併 `ed127d3`）
- **版本：** main `81dae8c`（含 G6-UI-FIX）
- **日期：** 2026-12-14
- **執行環境：** 主 tree 的 `tools/headless.sh`，聲音送 `nfnull`。測試期間 load average 約 29。
- **結論：** PASS（驗收條件 1～5 全部通過）。

## 結果

| 條件 | 結果 | 證據 |
|---|---|---|
| 1 `seek done` 的 `frame_ms` | PASS | 跑 2 次。暫停中 2 行（300、584）都是數字（521、557；759、823），`resume_ms=-`。播放中 1 行：`frame_ms=1896 resume_ms=1986`、`frame_ms=1394 resume_ms=1486`，`frame_ms` ≤ `resume_ms` |
| 2 `NFVIEW_NO_AUDIO=1` 切換音軌 | PASS | `audio track=es via=script ignored (no audio)`、`audio track=fr via=script ignored (no audio)`。沒有 `ignored` 的 `audio track=` 行 0 行 |
| 3 `kick` | PASS | 程式碼說明，`src/ui.rs:1454～1458`：先 `std::mem::take(&mut self.kick)`，再判斷 `is_paused() != paused_at_tick \|\| kicked`。說明寫明每個畫面都會清掉 |
| 4 `test-play 30` | PASS | 結束碼 0，`dropped=0 (0.00%)`，`p95|err|=0.7ms`，`nonmono=0` |
| 5 單元測試、clippy | PASS | `test result: ok. 230 passed; 0 failed; 1 ignored`。`cargo clippy --lib --bin nfview` 中 `src/ui.rs` 的警告 0 行 |
| core dump | 沒有 | 測試前 0，測試後 0 |

## 條件 1 輸出（第 1 次）

```
[ui] t=5.522 seek done target=300.000 first_pts=300.000 frame_ms=521 resume_ms=- sync_p95_2s=-
[ui] t=8.558 seek done target=584.000 first_pts=584.000 frame_ms=557 resume_ms=- sync_p95_2s=-
[ui] t=11.003 play via=space pos=584.000s latency=0.0ms
[ui] t=16.006 seek via=right target=598.968 from=588.968
[ui] t=20.001 seek done target=598.968 first_pts=599.000 frame_ms=1896 resume_ms=1986 sync_p95_2s=1.8ms
```

## 原始資料

`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/uifix.log` 與同目錄的 `uifix/`（本機，沒有 commit）。

## v0.2.0-rc.2 重測

- **版本：** v0.2.0-rc.3（`0eea37a`）。沿用 v0.2.0-rc.2 的結果，rc.3 的差異只有 nfplay。下表的結果是 v0.2.0-rc.2（`e66788a`）的執行檔測得（pm 決定，`handoff/KICKOFF-pm.md`）
- **執行檔：** `~/.local/bin/nfview-rc`（`/home/foxdie/.local/opt/nfplay/v0.2.0-rc.2/nfview`）
- **日期：** 2026-12-14 18:10～18:11
- **執行環境：** 主 tree 的 `tools/headless.sh`，聲音送 `nfnull`。
- **結論：** PASS（條件 1、2、4）。條件 3、5 是原始碼項目。

| 項目 | 結果 | 證據 |
|---|---|---|
| 1 `seek done` 的 `frame_ms` | PASS | 2 次。暫停中 300、584 都有數字（786、669；629、544），`resume_ms=-`。播放中：`frame_ms=1380 resume_ms=1405`、`frame_ms=1480 resume_ms=1574` |
| 2 `NFVIEW_NO_AUDIO=1` 切換音軌 | PASS | 2 行都是 `via=script ignored (no audio)` |
| 4 `test-play 30` | PASS | rc=0，`dropped=0 (0.00%)`，`p95|err|=0.7ms`，`nonmono=0` |

- 原始碼項目：主 tree `5da32d7` 的 `cargo test` 是 `260 passed; 0 failed; 1 ignored`。

原始資料：`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/rc022/`（本機，沒有 commit）。
