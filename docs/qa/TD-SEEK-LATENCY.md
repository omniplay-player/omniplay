# qa 報告：TD-SEEK-LATENCY

- **Issue／PR：** issue #57，PR #100（合併 commit `e8ef96f`）
- **版本：** main `1c920e7`（含 `e8ef96f`）。執行檔是主 tree 的 `target/release/nfview`（21:38 build），複製一份後測。不是 rc（v0.3.0）。
- **日期：** 2026-12-14 21:41～21:55
- **執行環境：** 主 tree 的 `tools/headless.sh`，聲音送 `nfnull`。只用公開測試內容 Sintel。每次執行都經 `tools/lowload.sh --max 4`，都是 `lowload=1`。
- **結論：** PASS（驗收條件 2，以及 `NFVIEW_SEEK_TRACE` 的開與關）。條件 1、3、4 是文件項目，見 `docs/perf/seek.md` 與 `docs/test-reports/TD-SEEK-LATENCY.md`。

## 結果

| 項目 | 結果 | 證據 |
|---|---|---|
| 有 trace：每次跳轉 1 行 `[seek-trace]` | PASS | `tools/perf/seek-trace.sh` 2 次，每次 3 行，rc=0。load 2.28～2.28、1.57～2.48 |
| 條件 2：各段加總和 `resume_ms` 相差 < 10% | PASS | 6 筆都是 `+0.0%`，見下表 |
| `[seek-trace]` 行沒有網址 | PASS | 6 行都沒有 `http` |
| 沒有 trace：0 行 `[seek-trace]` | PASS | 不設 `NFVIEW_SEEK_TRACE`，1 次，rc=0，load 0.79～0.94。`[seek-trace]` 0 行 |
| `[seek]` 行的欄位不變 | PASS | 有 trace 與沒有 trace 的 `[seek]` 行，欄位名稱集合相同 |
| core dump | PASS | 0 筆 |

用 `python3 -I tools/perf/seek-trace-sum.py` 彙整：

| run | target | resume_ms | 分段（req/ttfb/moof/frame/show/audio/out） | 總和 | 差 |
|---|---|---|---|---|---|
| 1 | 96 | 674 | 7/243/2/372/4/0/47 | 674.1 | +0.0% |
| 1 | 400 | 548 | 1/239/0/256/5/0/47 | 548.2 | +0.0% |
| 1 | 716 | 965 | 1/271/0/642/4/0/47 | 965.2 | +0.0% |
| 2 | 96 | 1220 | 1/495/0/456/9/212/47 | 1220.0 | +0.0% |
| 2 | 400 | 887 | 3/580/1/218/33/0/52 | 887.1 | +0.0% |
| 2 | 716 | 1181 | 1/310/1/709/22/91/47 | 1181.0 | +0.0% |

沒有 trace 的那次：`resume_ms` 是 845、512、1147。

## 觀察

- 9 次跳轉中有 3 次超過 1000 ms（1220、1181、1147）。超過的筆數比例和 `docs/perf/seek.md`（15 次中 6 次）相近。超過 1000 ms 的筆數，影片 TTFB 或第 1 張畫面前的等待都比較長。這和文件的主因 1、2 一致。
- 這是研究任務，播放行為沒有改。超過 1000 ms 不在本任務的驗收內，由 G6-SEEK-FIX2 處理。

## 原始資料

`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/tsl/`（本機，沒有 commit）。腳本是上一層的 `tsl.sh`。

## v0.3.0-rc.1 重測

- **版本：** v0.3.0-rc.1（`fff5da5`）
- **執行檔：** `~/.local/bin/nfview-rc` 與 `~/.local/bin/nfplay-rc`（`/home/foxdie/.local/opt/nfplay/v0.3.0-rc.1/`）
- **執行環境：** 主 tree 的 `tools/headless.sh`，聲音送 `nfnull`。只用公開測試內容與假資料。 每次都經 `tools/lowload.sh --max 4`。
- **日期：** 2026-12-14 23:26～23:43
- **結論：** PASS（條件 2 與 `[seek-trace]` 行）。

| 項目 | 結果 | 證據 |
|---|---|---|
| 有 trace：每次跳轉 1 行 | PASS | `tools/perf/seek-trace.sh` 2 次，每次 3 行，rc=0。load 1.09～1.71、3.51～3.51 |
| 2 各段加總和 `resume_ms` 相差 < 10% | PASS | 6 筆 −0.1%～+0.0%，見下表 |
| `[seek-trace]` 行沒有網址 | PASS | 6 行都沒有 `http` |

| run | target | resume_ms | 分段（req/ttfb/moof/frame/show/audio/out） | 總和 | 差 |
|---|---|---|---|---|---|
| 1 | 96 | 678 | 2/238/2/369/15/0/52 | 678.0 | +0.0% |
| 1 | 400 | 465 | 1/240/1/174/2/0/47 | 464.5 | −0.1% |
| 1 | 716 | 1031 | 0/217/0/553/22/191/47 | 1031.2 | +0.0% |
| 2 | 96 | 721 | 4/243/1/386/35/0/52 | 721.1 | +0.0% |
| 2 | 400 | 429 | 3/214/0/156/3/0/52 | 428.5 | −0.1% |
| 2 | 716 | 1013 | 1/266/2/654/38/0/52 | 1012.9 | −0.0% |

- 第 2 次的第 1 輪 `load_max=5.55 lowload=0`，不採用，重跑。

原始資料：`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/rc030/`（本機，沒有 commit）。腳本是上一層的 `rc030.sh` 與 `r30-*.sh`。
