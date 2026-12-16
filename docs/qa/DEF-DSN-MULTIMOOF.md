# qa 報告：DEF-DSN-MULTIMOOF

- **Issue／PR：** issue #228，PR #235（合併 commit `62ad90a`）
- **版本：** qa 用 `git archive 62ad90a` 自己 build 的 `omniplay`。sha256 開頭 `776cd3c23a4a6967`，和 platform 放的 `~/.local/opt/omniplay-dev/62ad90a/omniplay` 相同。
- **日期：** 2026-12-16（18:54～19:30）
- **判定：** PASS（不用帳號的範圍）。Disney+ 真實串流的部分還沒做，等 DSN-ACCT-1 的播放。

## 測試條件

- 只用公開測試內容（Angel One、Sintel）與 `--fake`。沒有送 Netflix 或 Disney+ 的請求。
- 每次用新的暫時 `HOME` 與 `XDG_*`。開視窗的指令都加主 tree 的 `tools/headless.sh`。
- 量測經 `tools/lowload.sh --max 99 --hold 1`。

## 結果

| 驗收 | 操作 | 結果 |
|---|---|---|
| 5：`cargo test` | `cargo test --release --locked` | exit 0。lib 564 passed、4 ignored、0 failed（合併前 559 passed、3 ignored）。`omniplay` 執行檔 19 passed |
| 1：新增的測試 | 同上 | `multimoof_audio_two_groups`、`multimoof_in_small_chunks`、`multimoof_job_sends_every_group`、`multimoof_one_frag_per_moof`、`multimoof_single_group_and_dash_unchanged` 都是 ok |
| 2：整合測試 | lib 測試執行檔 `--ignored --exact engine::tests::multimoof_angel_hls`（經 `tools/headless.sh`） | `1 passed`。`video groups [100, 100, 100] of 1500 frames; audio groups [188, 187, 188]`。影片分段 3 是 `moofs=3`，其他分段是 `moofs=1`。`frames: shown=1500 dropped=0 (0.00%) span=60.50s avg_fps=24.78`。`load_max=23.76` |
| 3：回歸 | `test-hls cenc 60` | `frames: shown=1500 dropped=0 (0.00%) span=60.49s avg_fps=24.78`。`moofs=1` 30 行。`load_max=15.91` |
| 3：回歸 | `test-play 60` | `frames: shown=1440 dropped=0 (0.00%) span=60.49s avg_fps=23.79`。沒有 `moofs` 的行（DASH）。`load_max=16.39` |
| 4：REQ-MSV-061 | 用 REQ-MSV-061 的 2 個搜尋式搜尋所有 log | 0 個檔案 |
| `--fake` 的 Disney+ 播放 | 選片畫面選 Disney+ 的片子播放，再按 `Esc`，base（`c77e354`）與新版 | 2 版都 exit 0，`license released` 1 次。新版多 4 行 `moofs=`，另外多 1 行 M6 的 `services enabled=`。其他只差數字 |

`load_max` 偏高是本機有不屬於本專案的負載，依決定 79 採用。

## 說明

- 第 1 次執行 `test-hls` 與 `test-play` 時，qa 把 stdout 丟掉了，結束報告的 `frames:` 行在 stdout，所以沒有記到。qa 保留 stdout 再執行 1 次，數字如上表。

## 沒有驗證的項目

- Disney+ 真實串流的多組分段：預期 `avg_fps` 約 23.9，log 有 `moofs` 大於 1 的行。等使用者的試看結束，lead 發 Disney+ 租約後，在 DSN-ACCT-1 的播放（REQ-MSV-021 的 5 分鐘）與 DSN-SYNC-1 第 2、3 次確認，結果補進本報告。
- clippy、regress：qa 沒有重跑，以 platform 的結果為準（`docs/test-reports/DEF-DSN-MULTIMOOF.md`）。
