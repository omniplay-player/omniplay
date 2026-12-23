# 測試報告：DEF-NF-PROFSW-PATH

- **Issue／PR：** issue #504，PR #506（head `ced0602e`）
- **Review：** PASS（head `ced0602e`）
- **合併 commit：** `ccebc4ae`（`tools/issue.py merge 506`）
- **版號線：** v0.13.0（pm 在 `485cc1de` 列入目標任務，緊急）
- **日期：** 2026-12-23

## 改動檔案（合併 commit 相對 main）

```
 docs/catalog/api.md | 5 +++--
 src/catalog.rs      | 8 +++++++-
 2 files changed, 10 insertions(+), 3 deletions(-)
```

- Netflix 切換設定檔的網址從 `/api/shakti/mre/profiles/switch` 改成 `/nq/website/memberapi/release/profiles/switch`。主機仍是 `www.netflix.com`。
- 舊路徑回 404（qa NF-OBS-PROFSW）。查詢參數、header、方法不變。
- 測試 `switch_without_pin_then_all_requests_use_new_profile` 加檢查：網址是新路徑，不含 `/api/shakti/`。

## 檢查程序

1. 合併前確認 PR head 是 `ced0602e`，最新 review 的 head 也是它。分支的基底是新歷史。
2. 用 `git merge-tree` 確認和 main、PR #505 都沒有衝突。
3. 本任務在目標任務中（pm `485cc1de`）。lead 要求先合併，所以排在 PR #505 之前。沒有用 `--force`。
4. 等 PR 的 Actions 通過。確認 `git log origin/main..main` 的作者都是 `wusung`。
5. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 506`。
6. 在合併 log 找修改過的測試。
7. 執行 `tools/regress.sh`。新版是合併後的執行檔，基準是前次 regress（DEF-HOVERCARD-META）。
8. 用 `browse --fake` 比對前一版（`a65fdac1`）與新版。2 個情境：Netflix 登入失效（`NFVIEW_FAKE_AUTH_EXPIRED=netflix`）、點卡片開詳細頁再按 `Esc`。

切換設定檔要真的 Netflix 帳號，假資料不送這個請求。實際切換由 qa 驗收。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| build、test、clippy | `tools/issue.py merge 506`（platform-merge） | 都通過。合計 passed 1125＋30＝1155，failed 0（和前次相同）。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-506.log` |
| 修改過的測試 | 第 6 步 | `catalog::tests::switch_without_pin_then_all_requests_use_new_profile ... ok` |
| regress | 第 7 步 | `summary pass=16 diff=0` |
| 假資料比對 | 第 8 步 | 2 個情境的截圖都和前一版相同（`cmp` 相同），log 除時間外相同 |
| PR 的 Actions | `gh pr checks 506` | `linux` pass（7m53s），`windows` pass（5m22s） |
| 合併與 push | 同 build | `MERGED PR #506` 為 `ccebc4ae`，已 push main。作者都是 `wusung`。issue #504 已關閉 |

## 其他

- 合併時 `lowload=1`（`load_max` 19.07）。
- 合併後立刻通知 qa 與 pm 可以驗收，再寫本報告。
- 已刪除 worktree `../wt/DEF-NF-PROFSW-PATH-swe-241/`，分支保留。
