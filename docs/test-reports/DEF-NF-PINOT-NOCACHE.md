# 測試報告：DEF-NF-PINOT-NOCACHE

- **Issue／PR：** issue #354，PR #359（head `ca2697e8`）
- **Review：** PASS（issue #354 lead 留言）
- **合併 commit：** `022c9d76`（`tools/issue.py merge 359`）
- **版號線：** v0.6.0（pm 在 `18843d5a` 加進目標任務）
- **日期：** 2026-12-18

## 改動檔案（合併 commit 相對 main）

```
 docs/catalog/api.md                    |  10 ++-
 src/catalog.rs                         |  57 +++++++++++++++---
 src/catalog_pinot.rs                   | 107 ++++++++++++++++++++++++++++++---
 src/msl.rs                             |   2 +-
 tests/fixtures/pinot/profile-gate.html |   6 ++
```

根因（swe 查明，見 issue #354 的留言）：qa 實測時 Pinot 讀不到快取。程式推論很可能是讀到設定檔選擇畫面的 `/browse` [不確定]。所以這個 PR 只做 issue 的第 2、3 點與診斷，沒有做第 4 點的修正。

修改：

- `no cache` 拆成 4 種：`no reactContext`、`no graphql`、`graphql data not object`、`profile gate`。HTML 有選擇畫面的標記時，種類是 `profile gate` [不確定]。處理不變，都改用 `loco`。
- 啟動時的 Pinot 區塊失敗時，首頁再 `GET /browse` 1 次。成功時用 Pinot，失敗時改用 `loco`。1 次首頁最多 1 次 `GET /browse`。

## 檢查程序

1. 合併前確認 PR head 是 `ca2697e8`，分支的基底是新歷史（`c895a66` 是它的祖先）。`git merge-tree` 對 main 沒有衝突。PR 的 Actions（`linux`、`windows`）都通過。
2. 確認 `docs/releases/next.md` 的 0.6.0 目標任務有 DEF-NF-PINOT-NOCACHE（`18843d5a`）。
3. 合併前確認 `git log origin/main..main` 的作者都是 `wusung`。
4. 合併經 `tools/lowload.sh --max 20 --hold 30` 等負載降下來，再執行 `tools/issue.py merge 359`。
5. 從 `../wt/platform-merge` 複製執行檔。它的 `src`、`tests`、`Cargo.*` 和合併 commit 相同。
6. 用新執行檔執行 `browse --fake`。指令加主 tree 的 `tools/headless.sh`，設 `NFVIEW_UI_LAYOUT=1` 與 `OMNIPLAY_NO_AUDIO=1`，用暫時的 `HOME` 與 4 個 XDG 變數，假資料是 `tests/fixtures/browse`。腳本是 `2:key=enter;4:key=down;5:key=right;6:key=down;8:key=q`。
7. 用 `tools/regress.sh` 比較新執行檔與前次結果（TD-SUB-TWTERMS-LOG 合併後）。

只用假資料。platform 沒有送服務的請求。

## 結果

| 驗收條件 | 指令或步驟 | 結果 |
|---|---|---|
| 1. 根因 | issue #354 的留言 | 有程式路徑與結論，不確定的標 [不確定] |
| 2. 每種失敗各有測試 | `cargo test` | `catalog_pinot::tests::cache_failure_kinds`、`catalog::tests::pinot_failures_use_loco` 都是 ok |
| 2. 再讀 `/browse` 1 次 | `cargo test` | `catalog::tests::pinot_start_error_reads_browse_again` 是 ok |
| 2. 一行試播 | `catalog_pinot` 的測試 | 6 個都是 ok（合併的 log） |
| 3. `browse --fake` 的流程不變 | 第 6 步 | 結束碼 0。`switched #1`，`page=home ready ms=501 rows=10 min_items=5`，`billboard service=netflix id=81005`，焦點照腳本移動，`quit via=Q`。log 沒有 `pinot`，`panic` 0 行 |
| 4. build、test、clippy | `tools/issue.py merge 359`（platform-merge） | 都通過。lib 862 passed，4 ignored，0 failed（前次 860）。`omniplay` 執行檔 24 passed。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-359.log` |
| 4. regress | 第 7 步 | `summary pass=16 diff=0`。`load_max` 是 81.95 |
| 4. PR 的 Actions | `gh pr checks 359` | `linux` pass（3m31s），`windows` pass（1m34s） |
| 5. Netflix 帳號實測 | qa | 合併後由 qa 用租約做（TD-NF-HOME-PINOT 驗收 6 重做） |
| 合併與 push | 同條件 4 | `MERGED PR #359 (DEF-NF-PINOT-NOCACHE) as 022c9d76; pushed main`。作者都是 `wusung` |
| 執行檔大小 | `ls -l` | 前次 31294272 bytes，改後 31267280 bytes |

## qa 實測時注意

- 這個 PR 沒有修正根因。Pinot 仍可能失敗並改用 `loco`。
- 記下 log 的 `pinot start page: <種類>` 與 `pinot failed: <種類>`。種類是 `profile gate` 時，根因的推論成立。

## 其他

- swe-180 的 worktree 已刪除（分支保留）。它的 scratchpad 沒有 build 產物，不用清理。
