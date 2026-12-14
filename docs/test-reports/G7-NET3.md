# 測試報告：G7-NET3

- **Issue／PR：** issue #13，PR #16（head `20306e0`）
- **Review：** PASS（PR #16 留言）
- **合併 commit：** `98094d9`（`tools/issue.py merge 16`，父 commit `6e0be4b`）
- **版號線：** v0.2.0 目標任務
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-14

## 改動檔案（合併 commit 相對 main）

```
 src/netflix.rs | 363 +++++++++++++++++++++++++++++++++++++++++++--------------
 src/player.rs  |   2 +-
 2 files changed, 275 insertions(+), 90 deletions(-)
```

沒有新增相依套件。

## 檢查程序

1. 確認主 tree 暫存區是空的，而且沒有進行中的合併。
2. 執行 `tools/issue.py merge 16`。
3. 在主 tree 重新 build，跑驗收條件 5。另外跑 `nfplay test-play`（`vo=null ao=null`）。不碰 Netflix。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0，38.63 秒 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 107 passed，另 1 passed，0 failed（合併前 lib 102 個） |
| 合併與 push | `tools/issue.py merge 16` | `MERGED PR #16 (G7-NET3) as 98094d9; pushed main` |
| 驗收條件 5 | `tools/headless.sh ./target/release/nfview test-play 20` | exit 0，統計如下 |
| CDM 迴歸 | `./target/release/nfplay test-play vo=null ao=null length=2`，2 次 | `0 0` |
| core dump | `coredumpctl list --since -10min` | 沒有新項目 |

```
frames: shown=481 dropped=0 (0.00%) span=20.54s avg_fps=23.37
sync (pts - clock, after 1 s): n=457 mean=-1.7ms p95|err|=4.6ms max|err|=10.3ms; startup max|err|=21.5ms; checkpoints=4 max|err|=3.7ms
cdm: nonmono=0 decode_errors=0
```

驗收條件 1～3 是單元測試，包含在上面的 `cargo test`。build 與 test 的 log：`docs/test-reports/.merge-PR-16.log`（本機，沒有 commit）。

## 交給 qa

- 依 issue #13 的「qa 驗收」實測，要經 `tools/nflease.py` 取得租約：正常播放與按 q 結束都印 `license released`，沒有 E123。
- 錯誤路徑以單元測試為準。
