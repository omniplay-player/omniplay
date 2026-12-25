# 測試報告：Y-ANON

Y-ANON（issue #803）分 3 個 PR 合併：第 1 次與 2 次 Redo。每個 PR 一節。

## PR #844（第 1 次）

- **Review：** PASS（PR #844，head `d54a6fb5`）
- **合併 commit：** `5624ef82`（`tools/issue.py merge 844`）
- **日期：** 2026-12-25

```
 src/browse_accounts.rs      |   6 ++-
 src/browse_youtube.rs       | 147 +++++++++++++++++++++++++++++++++++++++++++++++++----------
 src/browse_youtube_watch.rs |   2 +-
 src/youtube_catalog.rs      | 157 ++++++++++++++++++++++++++++++++++++++++++++++++++++++++--------
 src/youtube_play.rs         |  45 +++++++++++++++----
5 files changed, 304 insertions(+), 53 deletions(-)
```

| 項目 | 結果 |
|---|---|
| CI（head `d54a6fb5`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。log `docs/test-reports/.merge-PR-844.log` |
| regress | `summary pass=16 diff=0`。`load_max=13.32`，`lowload=1`（決定 79）。改到播放端 `youtube_play.rs`（沒有 cookie 時不帶 cookie 播放） |
| 合併與 push | `MERGED PR #844 (Y-ANON) as 5624ef82; pushed main` |

## PR #858（第 1 次 Redo）

- **Review：** PASS（PR #858，head `1820eafb`）
- **合併 commit：** `7e56971b`（`tools/issue.py merge 858`）
- **日期：** 2026-12-25

```
 src/browse_youtube.rs  | 103 +++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++--
 src/youtube_catalog.rs |  39 +++++++++-----------------
2 files changed, 113 insertions(+), 29 deletions(-)
```

| 項目 | 結果 |
|---|---|
| CI（head `1820eafb`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。log `docs/test-reports/.merge-PR-858.log` |
| regress | 不跑（決定 191，只改選片畫面 `browse_youtube.rs`、`youtube_catalog.rs`） |
| 合併與 push | `MERGED PR #858 (Y-ANON) as 7e56971b; pushed main` |

## PR #867（第 2 次 Redo）

- **Review：** PASS（PR #867，head `ae69099c`）
- **合併 commit：** `7e81a36a`（`tools/issue.py merge 867`）
- **日期：** 2026-12-25

```
 src/youtube_login.rs | 22 ++++++++++++++++++++++
1 file changed, 22 insertions(+)
```

| 項目 | 結果 |
|---|---|
| CI（head `ae69099c`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。log `docs/test-reports/.merge-PR-867.log` |
| regress | 不跑（決定 191，只改 `youtube_login.rs`，播放端只是呼叫端） |
| 合併與 push | `MERGED PR #867 (Y-ANON) as 7e81a36a; pushed main` |
