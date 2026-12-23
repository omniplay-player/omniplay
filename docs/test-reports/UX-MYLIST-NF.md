# 測試報告：UX-MYLIST-NF

- **Issue／PR：** issue #510，PR #513（head `5bab6f55`）
- **Review：** PASS（head `5bab6f55`）
- **合併 commit：** `c3c54d13`（`tools/issue.py merge 513`）
- **版號線：** v0.14.0（pm 在 `7746e0fd` 列入目標任務）。只合併到 main，不 pick 到 `release/v0.13.0`
- **日期：** 2026-12-24

## 改動檔案（合併 commit 相對 main）

```
 docs/catalog/api.md                 |  23 +++++++
 src/bin/omniplay/commands/browse.rs |  37 +++++++++++
 src/browse_home.rs                  |   8 +--
 src/catalog.rs                      | 126 ++++++++++++++++++++++++++++++++++++
 src/netdelay.rs                     |  31 +++++++++++
 5 files changed, 221 insertions(+), 4 deletions(-)
```

- Netflix 支援「我的清單」的加入與移除。每次送 1 個 `AddToPlaylist` 或 `RemoveFromPlaylist` 請求。
- HTTP 200 且沒有非空的 `errors` 才算成功。錯誤訊息不含回應內容。
- `Delayed`、`AuthExpired`、`NetflixLogin` 這 3 個包裝轉送新功能。

## 檢查程序

1. 合併前確認 PR head 是 `5bab6f55`，最新 review 的 head 也是它。分支的基底是新歷史。
2. 用 `git merge-tree` 確認和 main、PR #509、PR #512 都沒有衝突。
3. pm 在 `7746e0fd` 列入 0.14.0 目標任務後才合併。沒有用 `--force`。
4. 等 PR 的 Actions 通過。確認 `git log origin/main..main` 的作者都是 `wusung`。
5. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 513`。
6. 在合併 log 找新測試。
7. 執行 `tools/regress.sh`。新版是合併後的執行檔，基準是 PR #512 的 regress。
8. 用 `browse --fake` 比對前一版（`ec48c62a`）與新版：點卡片開詳細頁，再截圖。

加入與移除會改帳號資料，假資料不送這個請求。實測由 qa 用租約執行，只用原本不在清單的片，做完移除。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| build、test、clippy | `tools/issue.py merge 513`（platform-merge） | 都通過。合計 passed 1143＋31＝1174，failed 0。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-513.log` |
| 新測試 | 第 6 步 | `list_requests_and_answers`、`list_error_answers` 都是 `ok` |
| regress | 第 7 步 | `summary pass=16 diff=0` |
| 假資料比對 | 第 8 步 | 2 版都是 `page=details open`、`ready`。截圖相同（`cmp` 相同） |
| PR 的 Actions | `gh pr checks 513` | `linux` pass（7m30s），`windows` pass（5m31s） |
| 合併與 push | 同 build | `MERGED PR #513` 為 `c3c54d13`，已 push main。作者都是 `wusung`。issue #510 已關閉 |

## 其他

- 合併時 `lowload=0`（`load_max` 26.19）。build、test、clippy 仍然通過。
- PR 寫明 2 項不確定：`enableEntityCapabilityStates` 的值、`trackId` 的來源。
- 已刪除 worktree `../wt/UX-MYLIST-NF-swe-244/`，分支保留。
