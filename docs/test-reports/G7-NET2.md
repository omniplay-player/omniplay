# 測試報告：G7-NET2

- **Issue／PR：** issue #9，PR #11（head `dc9b4b3`）
- **Review：** PASS（PR #11 留言）
- **合併 commit：** `4a7a700`（`tools/issue.py merge 11`）
- **版號線：** v0.2.0 目標任務
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-14

## 改動檔案（合併 commit 相對 main）

```
 src/netflix.rs  | 190 ++++++++++++++++++++++++++++++++++++-------
 src/nfsource.rs | 245 ++++++++++++++++++++++++++++++++++++++++++++------------
 src/player.rs   |  28 ++++++-
 3 files changed, 383 insertions(+), 80 deletions(-)
```

PR 頁面的檔案清單另外列出 `docs/qa/DEF-X11-FS-POS.md` 與 `tasks/backlog.md`。原因是當時 origin/main 落後本機 main，不屬於本任務的改動。

## 檢查程序

1. 確認主 tree 暫存區是空的，而且沒有進行中的合併。
2. 執行 `tools/issue.py merge 11`。工具在 `../wt/platform-merge` 執行 build 與 test。通過後，工具在主 tree 合併並 push。
3. 在主 tree 重新 build，再跑驗收條件 4。不碰 Netflix。
4. 本分支改了 `src/player.rs` 的 Ctrl-C 處理，所以另外跑 `nfplay test-play`（`vo=null ao=null`）。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0，27.72 秒 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 87 passed，0 failed |
| 合併與 push | `tools/issue.py merge 11` | `MERGED PR #11 (G7-NET2) as 4a7a700; pushed main` |
| 驗收條件 4 | `tools/headless.sh ./target/release/nfview test-play 20` | exit 0，統計如下 |
| CDM 迴歸 | `./target/release/nfplay test-play vo=null ao=null length=2`，2 次 | `0 0` |
| Ctrl-C 迴歸 | `nfplay test-play vo=null ao=null length=60`，第 10 秒送 `kill -INT` | exit 0 |
| core dump | `coredumpctl list --since -15min` | 沒有新項目 |

```
frames: shown=481 dropped=0 (0.00%) span=20.02s avg_fps=23.97
sync (pts - clock, after 1 s): n=457 mean=-0.8ms p95|err|=1.1ms max|err|=14.3ms; startup max|err|=1.3ms; checkpoints=4 max|err|=1.0ms
cdm: nonmono=0 decode_errors=0
```

build 與 test 的 log：`docs/test-reports/.merge-PR-11.log`（本機，沒有 commit）。

## 交給 qa

- 依 issue #9 的「qa 驗收」實測，要經 `tools/nflease.py` 取得租約：
  1. `site ok` 之前按 Ctrl-C：印 `interrupted before license`，結束碼 130，沒有 license 請求。
  2. 正常播放與按 q 結束：印 `license released`。
