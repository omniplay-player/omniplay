# qa 報告：G7-SUBS

- **Issue：** issue #29（合併 `8f7377c`）
- **版本：** main `d0d2a46`（含 G7-SUBS 與 G7-SUBS-FIX `021fe69`）
- **日期：** 2026-12-14
- **執行環境：** 主 tree 的 `tools/headless.sh`，聲音送 `nfnull`。測試期間 load average 14～25。
- **結論：** PASS（驗收條件 1～4 全部通過）。

## 結果

| 條件 | 結果 | 證據 |
|---|---|---|
| 1 單元測試 | PASS | `ui::tests::prefetch_tracks`、`sub_cache_evicts_lru`、`sub_cache_keeps_shown_forced_default`、`failed_prefetch_of_the_pick_restores` 都 ok |
| 2 prefetch 範圍 | PASS | 見「條件 2：prefetch」。6 種預設語言的情況都和設計決定 1 相同 |
| 2 切換 10 種語言 | PASS | 12 個本機檔（`ka`～`kl`，複製自 `zh-Hant.vtt`），選 `ka`～`kj`。10 次都在 15 ms 內 `shown`（1.9～14.2 ms） |
| 2 `evict` | PASS | 第 9 種（`ki`）時 `evict ka`，第 10 種（`kj`）時 `evict kb` |
| 3 G5 字幕回歸 | PASS | 見「條件 3」。Sintel 線上字幕依序選 10 種，都在 1 s 內 `shown`（49.8～246.0 ms） |
| 3 `test-play 30` | PASS | 結束碼 0，`dropped=0 (0.00%)`，`p95|err|=3.6ms`，`nonmono=0` |
| 4 `cargo test`、clippy | PASS | `test result: ok. 230 passed; 0 failed; 1 ignored`。`src/ui.rs` 的 clippy 警告 0 行 |
| core dump | 沒有 | 測試前 0，測試後 0 |

## 條件 2：prefetch

選單順序是 `關閉 nl en fr de it pl pt ru es vi`，加上 `--subs` 的本機檔。

| 預設語言 | 位置 | `[ui] subtitles: prefetch` | 判定 |
|---|---|---|---|
| 沒有 | — | `(none)` | 符合 |
| `kf` | 中間 | `ke,kf,kg` | 符合（前 1、預設、後 1） |
| `nl` | 第 1 條 | `nl,en` | 符合（前面只有「關閉」） |
| `kl` | 最後 | `kk,kl` | 符合 |
| `zh-Hant` | 最後 | `vi,zh-Hant` | 符合 |
| `en` | 第 2 條 | `nl,en,fr` | 符合 |

- 沒有出現下載全部字幕的行為。

## 條件 3

`--subs tests/fixtures/subs/zh-Hant.vtt`，預設 `zh-Hant`，依序選 `nl en fr de it pl pt ru es vi`：

- 10 次都 `shown cues=26`，latency 49.8～246.0 ms。
- `pt` 時 `evict vi`，之後 `evict nl`、`evict en`、`evict fr`。這時快取有預設 `zh-Hant`、prefetch 的 `vi` 與選過的 6 條，共 8 條，加第 9 條時淘汰最久沒用的。預設的 `zh-Hant` 留在快取。
- `--sub-lang en`：`subtitles=en via=default`，`shown cues=26 latency=192.0ms`。

## 原始資料

`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/subs7.log` 與同目錄的 `subs7/`（本機，沒有 commit）。

## v0.2.0-rc.2 重測

- **版本：** v0.2.0-rc.3（`0eea37a`）。沿用 v0.2.0-rc.2 的結果，rc.3 的差異只有 nfplay。下表的結果是 v0.2.0-rc.2（`e66788a`）的執行檔測得（pm 決定，`handoff/KICKOFF-pm.md`）
- **執行檔：** `~/.local/bin/nfview-rc`（`/home/foxdie/.local/opt/nfplay/v0.2.0-rc.2/nfview`）
- **日期：** 2026-12-14 17:06、18:11～18:14
- **執行環境：** 主 tree 的 `tools/headless.sh`，聲音送 `nfnull`。Netflix 項目在 `RC-v0.2.0` 租約內，經 `tools/nflease.py run --`，片名 81205851。
- **結論：** PASS（條件 2、3）。

| 項目 | 結果 | 證據 |
|---|---|---|
| 2 切換 10 種本機字幕 | PASS | `ka`～`kj` 都 `shown`，5.2～6.5 ms |
| 2 `evict` | PASS | 第 9 種（`ki`）時 `evict ka`，第 10 種（`kj`）時 `evict kb` |
| 2 prefetch 範圍 | PASS | 預設在中間（`kf`）：`ke,kf,kg`。第 1 個（`nl`）：`nl,en`。最後 1 個（`kl`）：`kk,kl` |
| 3 線上字幕 10 種 | PASS | 都在 1 s 內 `shown`，39.9～777.2 ms |
| 3 `test-play 30` | PASS | rc=0，`dropped=0 (0.00%)`，`p95|err|=0.8ms`，`nonmono=0` |
| Netflix 字幕 | PASS | 第 1 次（17:06:20）：`NFVIEW_SUB_LANG=en`，`subtitles=en shown cues=742 latency=107.0ms`，`license released` |

原始資料：`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/rc022/`（本機，沒有 commit）。
