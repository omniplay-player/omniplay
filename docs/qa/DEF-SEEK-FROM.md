# qa 報告：DEF-SEEK-FROM

- **Issue：** issue #49（合併 `e054fe4`）
- **版本：** main `67493a1`（含 DEF-SEEK-FROM）。release/v0.2.0 的 pick（`e66788a`）等 rc.2 再測。
- **日期：** 2026-12-14
- **執行環境：** 主 tree 的 `tools/headless.sh`，加 `NFVIEW_AUDIO_STATS=1`。load average 9.6～27.7。
- **結論：** PASS（驗收條件 1～3）。條件 4 是 PR 內文的項目，qa 不判定。

## 結果

| 條件 | 結果 | 證據 |
|---|---|---|
| 1 每行 `[seek]` 都有數字的 `from=` | PASS | 4 個腳本共 38 行，`from=-` 0 行。見下表 |
| 2 其他欄位的計算不變 | PASS | `superseded` 的行和修正前的同一個腳本相同（G6-SEEK 條件 6：前 4 個 `superseded=1`、`first_pts=-`，最後 1 個有數字）。`frame_ms`、`resume_ms` 照常有值 |
| 3 `cargo test`、clippy | PASS | `test result: ok. 245 passed; 0 failed; 1 ignored`，含 `engine::tests::seek_from_before_the_clock_starts`。clippy 的警告檔案不含 `engine.rs`、`test_seek.rs`（`docs/qa/G6-SEEK.md` 同一組檔案） |

| 腳本 | `[seek]` 行數 | `from=-` | `superseded` |
|---|---|---|---|
| G6-SEEK 條件 1（10 個目標） | 10 | 0 | 0 |
| G6-SEEK 條件 2（`fwd`、`back` 各 10 次） | 21 | 0 | 14 |
| G6-SEEK 條件 6（0.2 s 間隔 5 次） | 5 | 0 | 4 |
| 時鐘開始前跳轉（0.2 s、0.4 s） | 2 | 0 | 1 |

時鐘開始前跳轉的輸出：

```
[seek] target=50.000 clamped=50.000 first_pts=- frame_ms=- resume_ms=- sync_p95_2s=- from=0.000 superseded=1
[seek] target=60.000 clamped=60.000 first_pts=60.000 frame_ms=1002 resume_ms=1220 sync_p95_2s=0.1 from=50.000
```

- 第 1 次跳轉在時鐘開始前，`from=0.000`（播放起點）。
- 第 2 次跳轉時，第 1 次還在緩衝，`from=50.000`（第 1 次的 `clamped`）。和 issue 的規則相同。
- 修正前（main `e4dfafc`）同一個條件 3 的腳本 `seek=878` 是 `from=-`。

## 原始資料

`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/deff.log` 與同目錄的 `deff/`（本機，沒有 commit）。

## v0.2.0-rc.2 重測

- **版本：** v0.2.0-rc.3（`0eea37a`）。沿用 v0.2.0-rc.2 的結果，rc.3 的差異只有 nfplay。下表的結果是 v0.2.0-rc.2（`e66788a`）的執行檔測得（pm 決定，`handoff/KICKOFF-pm.md`）
- **執行檔：** `~/.local/bin/nfview-rc`（`/home/foxdie/.local/opt/nfplay/v0.2.0-rc.2/nfview`）
- **日期：** 2026-12-14 17:46～18:02
- **執行環境：** 主 tree 的 `tools/headless.sh`，聲音送 `nfnull`。
- **結論：** PASS（條件 1、2）。

| 項目 | 結果 | 證據 |
|---|---|---|
| 1 `from=` 都有數字 | PASS | `test-seek` 的 `[seek] target=` 行，`from=-` 0 行（rc.1 有） |
| 2 其他欄位不變 | PASS | 連續跳轉時前 4 筆 `superseded=1`、`first_pts=-`，最後 1 筆有數字。`frame_ms`、`resume_ms` 照常有值 |

原始資料：`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/rc022/`（本機，沒有 commit）。

## v0.3.0-rc.1 重測

- **版本：** v0.3.0-rc.1（`fff5da5`）
- **執行檔：** `~/.local/bin/nfview-rc` 與 `~/.local/bin/nfplay-rc`（`/home/foxdie/.local/opt/nfplay/v0.3.0-rc.1/`）
- **執行環境：** 主 tree 的 `tools/headless.sh`，聲音送 `nfnull`。只用公開測試內容與假資料。
- **日期：** 2026-12-14 23:03～23:05
- **結論：** PASS（條件 1、2）。

| 項目 | 結果 | 證據 |
|---|---|---|
| 1 `from=` 都有數字 | PASS | c1 10 行、c2 21 行，`from=-` 0 行。TD-AUDIO-SWITCH-GAP 的 c6 與 t3 也都有數字 |
| 2 其他欄位不變 | PASS | c6 連續跳轉：前 4 筆 `superseded=1`、`first_pts=-`，第 5 筆有數字。c2 18 筆 `superseded=1` |

原始資料：`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/rc030/`（本機，沒有 commit）。腳本是上一層的 `rc030.sh` 與 `r30-*.sh`。
