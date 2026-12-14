# qa 報告：TD-SWITCH-END

- **Issue：** issue #40（合併 `e389f8a`）
- **版本：** main `e4dfafc`（含 TD-SWITCH-END）
- **日期：** 2026-12-14
- **執行環境：** 主 tree 的 `tools/headless.sh`，加 `NFVIEW_AUDIO_STATS=1`，`--content angel`（片長 60 s）。load average 18～23。
- **結論：** PASS（驗收條件 1～4）。

## 結果

| 條件 | 結果 | 證據 |
|---|---|---|
| 1 單元測試 | PASS | `audio::tests::switch_completes_at_end_without_new_samples`、`switch_at_end_after_the_old_pcm_ran_out`、`engine::tests::switch_after_the_end_completes` |
| 2 片尾的切換 | PASS | 見下表。4 次執行，切換事件都有 `resume_ms`，`track=` 換成新語言，片尾有 `end of stream`，跳回 10 s 後 stats 是新語言 |
| 3 TD-AUDIO-SWITCH-GAP 回歸 | PASS | 驗收 1～3 用同一個執行檔，結果見 `docs/qa/TD-AUDIO-SWITCH-GAP.md`。`test-play 30`：結束碼 0，`dropped=0 (0.00%)`，`p95|err|=3.3ms`，`nonmono=0` |
| 4 `cargo test`、clippy | PASS | `230 passed; 0 failed; 1 ignored`。`audio.rs` 的 clippy 警告 1 個（G6-SEEK 時已有），`engine.rs`、`test_seek.rs` 0 個 |

## 條件 2

| 執行 | 腳本 | 切換時位置 | 切換事件 | 跳回 10 s 後的 stats |
|---|---|---|---|---|
| e1 | `3:seek=57;58:track=es;65:seek=10;70:quit`（目標在片尾之後） | 59.989（已到片尾） | `resume_ms=819 gap_ms=819`，`done ... at end: the new track has no audio after the switch point` | `t=10.836 frames=41472 rms_src=-25.5 track=es` |
| e2 第 1 次 | `3:seek=55;7:track=es;14:seek=10;20:quit`（片尾前約 2 s） | 57.720 | `resume_ms=960 gap_ms=0` | `track=es`，`rms_src` -25.5～-28.9 |
| e2 第 2 次 | 同上 | 57.920 | `resume_ms=960 gap_ms=0` | `track=es` |
| e3 | `3:seek=55;7:track=fr;9:track=de;14:seek=10;20:quit`（`de` 在片尾前 0.8 s） | 59.200 | `de`：`resume_ms=910 gap_ms=139`，`at end` | `track=de` |

- 4 次都有 `[engine] end of stream at 59.989s; the last frame stays`。腳本最後跳回 10 s，所以結尾的 `ended=0` 是跳轉後的狀態。
- 4 次都沒有 panic，結束碼 0，`nonmono=0`。

## 原始資料

`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/bset.log` 與同目錄的 `bset/`（本機，沒有 commit）。

## v0.3.0-rc.1 重測

- **版本：** v0.3.0-rc.1（`fff5da5`）
- **執行檔：** `~/.local/bin/nfview-rc` 與 `~/.local/bin/nfplay-rc`（`/home/foxdie/.local/opt/nfplay/v0.3.0-rc.1/`）
- **執行環境：** 主 tree 的 `tools/headless.sh`，聲音送 `nfnull`。只用公開測試內容與假資料。
- **日期：** 2026-12-14 22:56～22:58
- **結論：** PASS（條件 2、3）。條件 1、4 是原始碼項目，rc build log 的 `cargo test` 是 lib 265 passed。

| 項目 | 結果 | 證據 |
|---|---|---|
| 2 e1（片尾後切換） | PASS | `es`：`resume_ms=855 gap_ms=855`，`done 855 ms after the call`。跳回 10 s 後 stats 是 `track=es` |
| 2 e2（片尾前 2 s） | PASS | 2 次都是 `resume_ms=960 gap_ms=0`，跳回 10 s 後 `track=es` |
| 2 e3（`fr` 後 `de`） | PASS | `fr` `superseded=1`。`de`：`resume_ms=1002 gap_ms=591`，`at end` |
| 3 TD-AUDIO-SWITCH-GAP 回歸 | PASS | 見 `docs/qa/TD-AUDIO-SWITCH-GAP.md` 的 v0.3.0-rc.1 一節 |

原始資料：`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/rc030/`（本機，沒有 commit）。腳本是上一層的 `rc030.sh` 與 `r30-*.sh`。
