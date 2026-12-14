# 測試報告：G7-NET

- **分支：** `G7-NET`（`3e201bd`，swe-13）
- **Review：** PASS，見 `handoff/G7-NET-review.md`
- **合併 commit：** `c04b2c3`（`git merge --no-ff G7-NET`，父 commit `7ba49c5`）
- **版號線：** v0.2.0 目標任務（舊交接單流程）
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-14

## 改動檔案

```
 src/msl.rs      | 103 +++++++++++--
 src/netflix.rs  | 195 ++++++++++++++++--------
 src/nfsource.rs | 454 ++++++++++++++++++++++++++++++++++++++++++++++++++++++++
 src/player.rs   | 111 ++++++++++++--
 4 files changed, 774 insertions(+), 89 deletions(-)
```

合併沒有衝突。沒有新增相依套件。

## 檢查程序

1. 執行 `git merge --no-ff --no-commit G7-NET`。
2. 執行 `cargo build --release --locked --bins` 與 `cargo test --locked`。
3. 驗收條件 6：用主 tree 的 `tools/headless.sh` 跑 `nfview test-play 20`。聲音送到 null sink `nfnull`。
4. 本分支改了 `src/player.rs` 的 Ctrl-C 處理，所以另外跑 `nfplay test-play`（`vo=null ao=null`）：正常播完 2 次，播放中送 SIGINT 1 次。
5. 不碰 Netflix。
6. 比對執行前後 nfview、nfplay 的 core dump 數。
7. 都通過後，commit 合併。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins` | exit 0。剩 1 個既有警告 |
| test | `cargo test --locked` | exit 0。lib 77 passed，0 failed（合併前 61 個）。含 1 s 逾時測試，lib 測試共 4.01 秒 |
| 驗收條件 6 | `tools/headless.sh ./target/release/nfview test-play 20` | exit 0，統計如下 |
| CDM 迴歸 | `./target/release/nfplay test-play vo=null ao=null length=2`，2 次 | `0 0` |
| Ctrl-C 迴歸 | `nfplay test-play vo=null ao=null length=60`，第 10 秒送 `kill -INT` | exit 0 |
| core dump | `coredumpctl list`，只算 nfview、nfplay | 測試前後都是 0 |

```
frames: shown=481 dropped=0 (0.00%) span=20.03s avg_fps=23.97
sync (pts - clock, after 1 s): n=457 mean=-0.9ms p95|err|=1.3ms max|err|=15.7ms; startup max|err|=2.2ms; checkpoints=4 max|err|=0.7ms
cdm: nonmono=0 decode_errors=0
```

## 交給 qa

- 依 `handoff/G7-NET.md` 的「qa 驗收」實測。要經 lead 的 Netflix 租約：
  1. `nfplay probe 81205851`：輸出和合併前相同。
  2. `license ok` 出現後、畫面出現前按 1 次 Ctrl-C：印 `interrupted before playback` 與 `license released`，結束碼 130，沒有 core。
  3. 播放中按 q：印 `license released`。
- review 指出：`from_manifest` 現在會檢查沒選到的音軌與字幕軌。真實 manifest 有任何一條不合格，整部片就無法播放。`nfplay probe` 會先暴露這個問題。
- review 建議另開單（由 lead 決定）：
  - license 之前按 Ctrl-C，程式仍會取 license。
  - license 之前按 Ctrl-C 時，訊息寫成「finishing license release」，內容不正確。
  - 第 1 次 license 沒有可用 key 時，那次 license 不會 release。
