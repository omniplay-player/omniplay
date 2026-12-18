# 測試報告：DEF-NF-PINOT-GATE

- **Issue／PR：** issue #362，PR #363（head `c0173302`）
- **Review：** PASS（issue #362 lead 留言）
- **合併 commit：** `3d10356f`（`tools/issue.py merge 363`）
- **版號線：** v0.6.0 的診斷。lead 指示不 pick 到 `release/v0.5.0`
- **日期：** 2026-12-18

## 改動檔案（合併 commit 相對 main）

```
 docs/catalog/api.md                   |  14 ++-
 src/catalog.rs                        |  46 +++++++--
 src/catalog_pinot.rs                  | 181 ++++++++++++++++++++++++++++++++--
 src/msl.rs                            |   8 +-
 tests/fixtures/pinot/split-cache.html |   7 ++
```

Pinot 讀不到快取時，再讀 `/browse` 後印 1 行結構診斷：

```
[catalog] pinot cache: ROOT_QUERY <none|inside|outside>, pinotBrowsePage <none|inside|outside>, script <名稱|->
```

`inside` 與 `outside` 指 `msl::react_context` 解析的範圍。新增種類 `cache outside reactContext`：HTML 有 `ROOT_QUERY`，但不在解析範圍內。`profile gate` 只用在 HTML 沒有 `ROOT_QUERY`、而且有選擇畫面字串時。這個 PR 只做診斷，不做容錯讀取（見 PR #363）。

## 檢查程序

1. 合併前確認 PR head 是 `c0173302`，分支的基底是新歷史（`c895a66` 是它的祖先）。`git merge-tree` 對 main 沒有衝突。
2. 確認 `docs/releases/next.md` 的 0.6.0 目標任務有 DEF-NF-PINOT-GATE。
3. 等 PR 的 Actions（`linux`、`windows`）都通過。
4. 合併前確認 `git log origin/main..main` 的作者都是 `wusung`。
5. 合併經 `tools/lowload.sh --max 20 --hold 30` 等負載降下來，再執行 `tools/issue.py merge 363`。
6. 從 `../wt/platform-merge` 複製執行檔。它的 `src`、`tests`、`Cargo.*` 和合併 commit 相同。
7. 用新執行檔執行 `browse --fake`。指令加主 tree 的 `tools/headless.sh`，設 `NFVIEW_UI_LAYOUT=1` 與 `OMNIPLAY_NO_AUDIO=1`，用暫時的 `HOME` 與 4 個 XDG 變數，假資料是 `tests/fixtures/browse`。腳本是 `2:key=enter;4:key=down;5:key=right;6:key=down;8:key=q`。
8. 用 `tools/regress.sh` 比較新執行檔與前次結果（DEF-BACK-SHRINK 合併後）。

只用假資料。platform 沒有送服務的請求。

## 結果

| 驗收條件 | 指令或步驟 | 結果 |
|---|---|---|
| (a) 快取在另 1 段指派 | `cargo test` | `cache_outside_kind_and_diag`、`pinot_start_error_reads_browse_again` 都是 ok |
| (b) 沒有 `ROOT_QUERY` | `cargo test` | `cache_outside_kind_and_diag`、`cache_failure_kinds` 都是 ok |
| (c) 診斷行沒有值與 id | `cargo test` | `cache_diag_format` 是 ok |
| `browse --fake` | 第 7 步 | 結束碼 0。`switched #1`，`page=home ready ms=507 rows=10 min_items=5`，`billboard service=netflix id=81005`，`quit via=Q`。log 沒有 `pinot`，`panic` 0 行 |
| build、test、clippy | `tools/issue.py merge 363`（platform-merge） | 都通過。lib 865 passed，4 ignored，0 failed（前次 863）。`omniplay` 執行檔 24 passed。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-363.log` |
| regress | 第 8 步 | `summary pass=16 diff=0`。`load_max` 是 30.18 |
| PR 的 Actions | `gh pr checks 363` | `linux` pass（3m20s），`windows` pass（1m47s） |
| 合併與 push | 同上 | `MERGED PR #363 (DEF-NF-PINOT-GATE) as 3d10356f; pushed main`。作者都是 `wusung` |
| 執行檔大小 | `ls -l` | 前次 31269224 bytes，改後 31273856 bytes |

## qa 實測時注意

- Netflix 帳號實測時，首頁的 log 有 1 行 `pinot cache: ...`。記下 `ROOT_QUERY` 與 `pinotBrowsePage` 的位置，與 `script` 的名稱。
- 種類是 `cache outside reactContext` 時，快取在另 1 段指派的推測成立。

## 其他

- swe-184 的 worktree（`DEF-NF-PINOT-NOCACHE-redo-swe-184`）已刪除（分支保留）。它的 scratchpad 有 `target/`（約 1.6 GB），platform 已刪除。
