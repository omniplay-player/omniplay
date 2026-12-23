# 測試報告：UX-HOVERCARD-NF

- **Issue／PR：** issue #514，PR #517（head `92f2c1be`）
- **Review：** 第 2 輪 PASS（head `92f2c1be`，只解衝突）
- **合併 commit：** `f015c5ab`（`tools/issue.py merge 517`）
- **版號線：** v0.14.0（pm 在 `115cbd50` 列入目標任務）。只合併到 main，不 pick 到 `release/v0.13.0`
- **日期：** 2026-12-24

## 改動檔案（合併 commit 相對 main）

```
 docs/design/UX-HOVERCARD-NF.md      |  90 ++++++++++++++++
 src/bin/omniplay/commands/browse.rs |  10 ++
 src/browse.rs                       | 136 ++++++++++++++++++++----
 src/browse_home.rs                  | 199 +++++++++++++++++++++++++++---------
 src/catalog.rs                      |  68 +++++++++++-
 src/netdelay.rs                     |   5 +
 src/service.rs                      |   7 ++
 7 files changed, 443 insertions(+), 72 deletions(-)
```

- Netflix 的展開卡片改讀 `DetailModal`，只送 1 個請求。Disney+ 照舊讀 `details`。
- `DetailModal` 依片子 id 快取 1 小時。詳細頁用同一個快取，卡片讀過的片子不再送第 2 次。
- 第 1 行：種類、分級框、季數或片長、高畫質框。第 2 行：最多 3 個類型。
- 有進度的片子不畫分級與類型。

## 檢查程序

1. 第 1 輪（head `984d0f06`）和 main 有 4 處衝突。platform 在 issue 退回，swe 合併 main 後重新 review。
2. 合併前確認 PR head 是 `92f2c1be`，最新 review 的 head 也是它。用 `git merge-tree` 確認和 main 沒有衝突。
3. 本任務在 0.14.0 目標任務中（`115cbd50`）。沒有用 `--force`。
4. 等 PR 的 Actions 通過。確認 `git log origin/main..main` 的作者都是 `wusung`。
5. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 517`。
6. 在合併 log 找 PR 驗收對照表列的測試。
7. 執行 `tools/regress.sh`。新版是合併後的執行檔，基準是 UX-MYLIST-NF 的 regress。
8. 用 `browse --fake` 比對前一版（`c3c54d13`）與新版。選設定檔後移到第 9 排「卡片測試」。展開第 1 張（89301）與第 4 張（89305）卡片，再截圖。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| build、test、clippy | `tools/issue.py merge 517`（platform-merge） | 都通過。合計 passed 1147＋31＝1178，failed 0（前次 1174，多 4 個）。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-517.log` |
| 驗收對照的測試 | 第 6 步 | 8 個都是 `ok`：`card_details_once_and_home_clears`、`card_details_not_for_mouse_passing`、`card_line_parts`、`card_meta_from_modal`、`card_text_progress_has_no_meta`、`card_line_keeps_layout`、`card_genres_second_line`、`card_modal_cached_for_details_page` |
| regress | 第 7 步 | `summary pass=16 diff=0` |
| 假資料：89301（有進度的電影） | 第 8 步 | 前一版第 1 行是「[普遍級] 1 小時 30 分鐘」。新版是「電影 1 小時 30 分鐘」，沒有分級框 |
| 假資料：89305（影集） | 第 8 步 | 前一版第 1 行是「1 季」。新版是「影集 1 季」 |
| 假資料：請求 | 第 8 步 | 2 版都是每張卡片 1 次 `card details request`。卡片外框大小相同 |
| PR 的 Actions | `gh pr checks 517` | `linux` pass（15m50s），`windows` pass（4m20s） |
| 合併與 push | 同 build | `MERGED PR #517` 為 `f015c5ab`，已 push main。作者都是 `wusung`。issue #514 已關閉 |

## 其他

- 合併時 `lowload=0`（`load_max` 27.40）。build、test、clippy 仍然通過。
- 假資料的來源沒有 `DetailModal`，所以 2 張卡片沒有類型。Netflix 的實際內容由 qa 驗收。
- PR 寫明 4 個 Scope 外的檔案（`service.rs`、`netdelay.rs`、`commands/browse.rs`、`catalog.rs` 的快取），由 lead 在 review 確認。
- 已刪除 worktree `../wt/UX-HOVERCARD-NF-design-245/`，分支保留。
