# 測試報告：TD-NF-FINISH-WAIT

- **Issue／PR：** issue #260，PR #263（head `4995c69`）
- **Review：** PASS（`f90d89a`），合併 main 後補審 PASS（`4995c69`，issue #260 lead 留言）
- **合併 commit：** `f2da043`（`tools/issue.py merge 263`）
- **版號線：** v0.5.0
- **日期：** 2026-12-17

## 改動檔案（合併 commit 相對 main）

```
 src/bin/omniplay/commands/browse.rs |  13 ++--
 src/bin/omniplay/commands/play.rs   |  20 +++--
 src/browse.rs                       |  18 +++--
 src/events.rs                       | 144 ++++++++++++++++++++++++++++--------
 src/playreport.rs                   |  95 +++++++++++++++---------
```

## 機械式衝突（lead 決定 107 補充）

UX-NAV-DSN（`9cc3af8`）合併後，本分支和 main 在 `src/bin/omniplay/commands/browse.rs` 的 2 行 `use` 衝突。platform 在 `../wt/platform-merge` 把 main 合併進分支，取 2 邊的聯集：

```
use omniplay::service::{NavPage, PageError, Profile, ProfileError, Res, Secret, ServiceId, TitleKey};
use omniplay::{events, netdelay, netflix, playreport, poster, testcontent};
```

- 其他檔案自動合併。`Cargo.toml`、`Cargo.lock` 和 main 相同。
- 驗證：build 與 clippy `-D warnings` 都通過，沒有 `unused import`。`cargo test` lib 643 passed。regress `pass=16 diff=0`。
- commit `4995c69`（parent `f90d89a` 與 `b47cec1`），push 到 `TD-NF-FINISH-WAIT`。lead 補審 PASS 後合併。

## 檢查程序

1. 合併前確認 PR head 是 `4995c69`。`git merge-tree` 對 main 沒有衝突。
2. 合併經 `tools/lowload.sh --max 99 --hold 1` 取得 `nfperf.lock` 後執行（等待 18 s），再執行 `tools/issue.py merge 263`。
3. 從 `../wt/platform-merge` 複製執行檔。它的 `src` 和合併 commit 相同。
4. 跑 PR #263 的腳本：`NFVIEW_FAKE_PROGRESS_DELAY_MS=1000`，`2:key=enter;4:key=enter;12:key=q;13:key=enter;21:key=q;25:key=q`。fixture 拿掉 `profiles.json`。用主 tree 的 `tools/headless.sh`，暫時的 `HOME` 與 `XDG_*`。
5. 用 `tools/regress.sh` 比較新執行檔與前次結果。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build、test、clippy | `tools/issue.py merge 263`（platform-merge） | 都通過。lib 652 passed，4 ignored，0 failed。`omniplay` 執行檔 20 passed。log `docs/test-reports/.merge-PR-263.log` |
| 合併與 push | 同上 | `MERGED PR #263 (TD-NF-FINISH-WAIT) as f2da043; pushed main` |
| 按 `Q` 到畫面關閉 | 上面的腳本，事件延遲 1000 ms | 第 1 次 9 ms（`t=12.001` 到 `t=12.010`），第 2 次 9 ms（`t=21.000` 到 `t=21.009`） |
| `stop` 的位置 | 同上 | 2 次都在 `license released` 之後、下一次 `start` 之前 |
| 程式結束 | 第 3 次 `key=q` | `quit via=Q`，`finish: waited 0 ms for the last events`。結束碼 0 |
| log | 同上 | `panic` 0 行 |
| regress | `tools/regress.sh --bin <新> --base <前次>` | `summary pass=16 diff=0`。`load_max` 是 16.74 |

## 沒有驗證的項目

- 改前與改後的時間比較：改前的執行檔（UX-NAV-DSN 合併後）沒有 `NFVIEW_FAKE_PROGRESS_DELAY_MS`，事件不延遲，無法比較。改前的量測以 PR #263 的 `9a0a2a6` 為準。
- Netflix 真實播放：由 qa 實測。判定條件見 issue #260 review N1：`stop` 在程式結束前、而且在下一次 `start` 之前出現。`stop` 在 release 之前不算失敗。
