# 測試報告：DEF-EP-UNRELEASED

- **Issue／PR：** issue #525，PR #526（head `bc97deb4`）
- **Review：** 第 2 輪 PASS（head `bc97deb4`，加上決定 166 的片尾位置）
- **合併 commit：** `58b397c1`（`tools/issue.py merge 526`）
- **版號線：** v0.16.0（pm 在 `77b24dd9` 列入目標任務）。只合併到 main，不 pick 到 `release/v0.15.0`
- **日期：** 2026-12-24

## 改動檔案（合併 commit 相對 main）

```
 docs/design/DEF-EP-UNRELEASED.md                |  67 ++++
 src/browse.rs                                   | 102 +++++-
 src/browse_details.rs                           | 127 +++++++-
 src/catalog.rs                                  | 410 +++++++++++++++++++++---
 src/disney_catalog.rs                           |   2 +
 src/player_next.rs                              |  59 +++-
 tests/fixtures/browse/titles-ux-unreleased.json |  10 +
 7 files changed, 711 insertions(+), 66 deletions(-)
```

- Netflix 的季清單與集清單改讀網頁版的 GraphQL 請求。`hasNextPage` 是 `true` 時，這一季改走 Falcor。
- 還沒上線的集顯示上線文字，沒有簡介與進度條，不能播放，也不能當成下一集。
- 片尾位置依決定 166 另外讀取。

## 檢查程序

1. 合併前確認 PR head 是 `bc97deb4`，最新 review 的 head 也是它。用 `git merge-tree` 確認和 main 沒有衝突。
2. 本任務在 0.16.0 目標任務中（`77b24dd9`）。沒有用 `--force`。
3. 等 PR 的 Actions 通過。確認 `git log origin/main..main` 的作者都是 `wusung`。
4. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 526`。
5. 在合併 log 找本任務的測試。
6. 執行 `tools/regress.sh`。新版是合併後的執行檔，基準是 UX-KIND-LABEL-NF 的 regress。
7. 用 `browse --fake` 比對前一版（`12bccfcb`）與新版。選設定檔後搜尋「未上線測試」，開啟詳細頁，捲到集清單再截圖。
8. 同第 7 步，用方向鍵移到第 6 集，按 `Enter`。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| build、test、clippy | `tools/issue.py merge 526`（platform-merge） | 都通過。合計 passed 1158＋31＝1189，failed 0（前次 1179，多 10 個）。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-526.log` |
| 本任務的測試 | 第 5 步 | 都是 `ok`：`seasons_and_episodes_graphql`、`episodes_fall_back_to_falcor`、`episode_credits_read_once`、`late_credits_read`、`pick_skips_unreleased`、`unreleased_episodes_page`、`no_availability_fields_all_playable`、`unreleased_next_is_last` |
| regress | 第 6 步 | `summary pass=16 diff=0` |
| 假資料：集清單 | 第 7 步 | 新版 log 有 `episodes season=89961 unavailable=2`。前一版第 5、6 集寫「15 分鐘」與簡介，第 5 集有進度條。新版第 5 集寫「於 12 月 31 日上線」，第 6 集寫「即將上線」，2 集都沒有簡介與進度條。第 1～4 集 2 版相同 |
| 假資料：播放第 6 集 | 第 8 步 | 前一版 `play service=netflix id=89950106`。新版 `episode unavailable id=89950106`，沒有開始播放 |
| PR 的 Actions | `gh pr checks 526` | `linux` pass（7m42s），`windows` pass（5m22s） |
| 合併與 push | 同 build | `MERGED PR #526` 為 `58b397c1`，已 push main。作者都是 `wusung`。issue #525 已關閉 |

## 其他

- 合併時 `lowload=0`（`load_max` 27.69）。build、test、clippy 仍然通過。
- 假資料不經 GraphQL。Netflix 的季清單、集清單、上線文字與片尾位置由 qa 實測。
- PR 改了 Scope 外的 `src/disney_catalog.rs`（2 行，新欄位的預設值），由 lead 在 review 確認。
- 已刪除 worktree `../wt/DEF-EP-UNRELEASED-swe-248/`，分支保留。
