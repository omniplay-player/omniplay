# qa 報告：B3-PLAY

- **Issue／PR：** issue #32，PR #41（合併 commit `9be89cf`）

## v0.3.0-rc.1 重測

- **版本：** v0.3.0-rc.1（`fff5da5`）
- **執行檔：** `~/.local/bin/nfview-rc`（`/home/foxdie/.local/opt/nfplay/v0.3.0-rc.1/`）
- **執行環境：** 假資料項目用主 tree 的 `tools/headless.sh`，聲音送 `nfnull`。真實帳號項目在 `RC-v0.3.0` 租約內（b3a、b3b），經 `tools/nflease.py run --`。
- **日期：** 2026-12-14 22:57～2026-12-15 00:35
- **結論：** 條件 1～6 與 REQ-BRW-022 PASS。條件 7（REQ-BRW-062）：CPU PASS，PSS 327 MiB 超過 300 MiB。單獨 `test-play` 的對照也是 325～326 MiB。判定交 pm。條件 8～10 是原始碼與 PR 項目，rc build log 的 `cargo test` 是 lib 265 passed。

| 項目 | 結果 | 證據 |
|---|---|---|
| 1 詳細頁 → 播放 → `Esc`（假資料） | PASS | `playing`、`play end ... via=Esc license released`、`back from play id=81034`、`page=details ready` 依序出現 |
| 2 再播 → `Q`（假資料） | PASS | 第 2 次 `play end ... via=Q license released`，回到同一個詳細頁，結束碼 0 |
| 3 影集的集 | PASS | 第 2 季，往下移 2 次到 `episode=2`，播放 `id=95034102`，`Esc` 後 `back from play id=81034 season=1 episode=2`，季與集的選取不變 |
| 4 「準備播放」時 `Esc`（真實帳號） | PASS | b3b：`play prepare` 後 0.3 s `play cancel id=20557937 via=Esc`，回到詳細頁，沒有 license，沒有 panic |
| 5 播放中 Ctrl-C（真實帳號） | PASS | b3b：再播放 15 s 後 1 次 SIGINT，`play end ... via=Ctrl-C license released`，結束碼 130 |
| 6 沒有登入資料 | PASS | 暫存的 `HOME`：結束碼 1，`Error: 需要登入：找不到登入資料。請先執行 nfplay login，再重新播放。`。訊息依 DEF-BRAND-TEXT 刪除了服務名稱 |
| 6 `test-play 30` | PASS | `tools/regress.sh`：`summary pass=16 diff=0` |
| 6 B3 回歸 | PASS | 見 `docs/qa/B3.md` 的 v0.3.0-rc.1 一節 |
| REQ-BRW-022（真實帳號） | PASS | b3a：「繼續觀看」第 1 部，從 bookmark 14 s 開始。`Esc` 回詳細頁（`release_ms=198`），Enter 再播，`q` 結束（`release_ms=199`）。2 次都 `license released` |
| 7 REQ-BRW-062 CPU ≤ 40% | PASS | brp2：`cpu_avg=27.1%` |
| 7 REQ-BRW-062 PSS ≤ 300 MiB | 超過 | brp2：`pss_avg=327MiB pss_max=334MiB` |

條件 7 的量測：假資料 → 播放 Sintel，60 s，經 `tools/lowload.sh --max 4`（`lowload=1`）。每輪先量單獨的 `test-play` 當對照。

| 量測 | load（前／後） | 結果 |
|---|---|---|
| ctl1（`test-play`） | 2.36／3.88 | `cpu_avg=28.6% pss_avg=325MiB`，`dropped=0 (0.00%)` |
| brp1（瀏覽 → 播放） | 3.30／4.00 | `procs=2`，`cpu_avg=41.6% pss_avg=444MiB`。量到 2 個程序，不採用 |
| ctl2（`test-play`） | 3.14／2.94 | `cpu_avg=28.7% pss_avg=326MiB`，`dropped=0 (0.00%)` |
| brp2（瀏覽 → 播放） | 2.17／1.35 | `cpu_avg=27.1% pss_avg=327MiB`，`dropped=0 (0.00%)`，`release_ms=29` |

- 瀏覽 → 播放比單獨播放多 1 MiB。超過的部分來自播放本身，組成見 `docs/perf/memory.md`（TD-PSS-BUDGET）。
- b3a 在租約內量到 `cpu_avg=30.6% pss_avg=333MiB`（load 5.47），只記錄（lead 決定 53）。
- 假資料的 `play prepare` 很快，條件 4 在真實帳號測。cookie、token 與帶 query 的網址在 log 中都是 0 筆。

原始資料：`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/rc030/b3p/`、`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/rc030/b3pf/`、`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/nf30/`（本機，沒有 commit）。
