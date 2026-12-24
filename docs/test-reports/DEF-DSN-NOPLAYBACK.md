# 測試報告：DEF-DSN-NOPLAYBACK

- **Issue／PR：** issue #567，PR #573（分支 `DEF-DSN-NOPLAYBACK`，原 head `f78723d8`，合併 main 後 head `f238eea2`）
- **Review：** PASS（head `f78723d8`）。合併 commit `f238eea2` 補審 PASS
- **合併 commit：** `3fc0ce97`（`tools/issue.py merge 573`）
- **版號線：** v0.19.0 的修正。照 pm 的計畫只 pick `f78723d8` 到 `release/v0.19.0`（`c5a09d51`），出 v0.19.0-rc.2
- **日期：** 2026-12-24
- **rc：** v0.19.0-rc.2（`c5a09d51`），release 分支的 build 與 test 通過（passed 1265＋30，failed 0）

## 改動檔案（合併 commit 相對 main）

```
 src/bin/omniplay/commands/browse.rs |  31 +++-
 src/browse.rs                       | 128 ++++++++++++++-
 src/browse_profile.rs               | 312 +++++++++++++++++++++++++++++++++++-
 src/disney_play.rs                  | 135 +++++++++++++++-
 4 files changed, 593 insertions(+), 13 deletions(-)
```

- Disney+ 的登入資料換掉後，重跑設定檔流程，再載入首頁。
- 播放前比對 token 的設定檔和 browse 選的設定檔，不同時停止並提示重新選擇。

## 機械式衝突（決定 107 補充，第 4 種）

- 第 1 次 `tools/issue.py merge 573` 停在衝突。main 合併 PR #564 後，`src/bin/omniplay/commands/browse.rs` 的 `use` 區有衝突。
- main 新增 `use omniplay::disney_grid;`。本分支在 `disney_play` 的匯入清單加了 `BrowseProfile`。
- 解法：取聯集，2 行都保留：`use omniplay::disney_grid;` 與 `use omniplay::disney_play::{self, Account, BrowseProfile};`。
- 在 `../wt/platform-merge` 把 main 合進分支，commit `f238eea2`（`DEF-DSN-NOPLAYBACK: merge main (mechanical conflict: src/bin/omniplay/commands/browse.rs)`）。build、test（lib passed 1291，bin passed 30）、clippy（沒有 `unused import` 警告）、regress（`summary pass=16 diff=0`）都通過後，push 到功能分支。
- lead 安排補審合併 commit，PASS 後才合併到 main。

## 檢查程序

1. 補審後確認 PR head 是 `f238eea2`，最新 review 的 head 也是它。
2. 目標任務行有 DEF-DSN-NOPLAYBACK。沒有用 `--force`。
3. 等 PR 的 Actions 通過。確認 `git log origin/main..main` 的作者都是 `wusung`。
4. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 573`。
5. 在合併 log 找本任務的測試。
6. 用 `tools/release.py pick 0.19.0 f78723d8` 揀到 `release/v0.19.0`，再執行 `tools/release.py rc 0.19.0`。
7. rc.2 出版後執行 `tools/regress.sh`。新版是合併後的執行檔，基準是 UX-RELOGIN-VISIBLE 的 regress。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| build、test、clippy | `tools/issue.py merge 573`（platform-merge） | 都通過。lib passed 1301，bin passed 30，failed 0。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-573.log` |
| 本任務的測試 | 第 5 步 | `replaced_login_lists_again_and_switches_back`、`own_write_is_not_a_replacement`、`replaced_login_remembered_pin_opens_pin_box`、`relogin_and_replaced_login_run_the_profile_flow`、`no_playback_line_has_types_not_ids` 都是 `ok` |
| pick 與 rc.2 | 第 6 步 | `picked f78723d8 -> c5a09d51`。`RELEASE RC v0.19.0-rc.2 @ c5a09d51d` |
| regress | 第 7 步 | `summary pass=16 diff=0` |
| PR 的 Actions | `gh pr checks 573` | `linux` pass（8m1s），`windows` pass（6m28s） |
| 合併與 push | 同 build | `MERGED PR #573` 為 `3fc0ce97`，已 push main。作者都是 `wusung` |

## 其他

- 合併時 `lowload=0`（`load_max` 25.43）。build、test、clippy 仍然通過。
- 假資料沒有換掉登入資料檔的情境，沒有執行 `browse --fake` 比對。Disney+ 實測要租約，由 qa 用 rc.2 試驗。
- 已刪除 worktree `../wt/DEF-DSN-NOPLAYBACK-swe-266/`，分支保留。
