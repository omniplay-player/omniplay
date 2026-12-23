# 測試報告：DEF-NF-PROFSW-PATH（redo）

- **Issue／PR：** issue #504，PR #512（分支 `DEF-NF-PROFSW-PATH-redo`，head `53c27bd2`）
- **Review：** PASS（head `53c27bd2`）
- **合併 commit：** `ec48c62a`（`tools/issue.py merge 512`）
- **release 分支：** pick 到 `release/v0.13.0` 為 `0c4e0dbc`，在 `v0.13.0-rc.2`
- **版號線：** v0.13.0 rc.2（rc.1 判定 Redo，目標任務行 `bd43d2d0`）
- **日期：** 2026-12-24

## 改動檔案（合併 commit 相對 main）

```
 docs/catalog/api.md  |  12 ++-
 src/browse_home.rs   |   2 +-
 src/catalog.rs       | 252 +++++++++++++++++++++++++++++++++++++++++++++++++--
 src/catalog_gql.rs   |   2 +-
 src/catalog_pinot.rs |   2 +-
 src/msl.rs           | 140 +++++++++++++++++++++++++---
 6 files changed, 383 insertions(+), 27 deletions(-)
```

- 切換成功的條件：HTTP 200，且回應是有 `isKids` 鍵的 JSON 物件，或 `status: success`。
- 所有用戶端共用同一組 session cookie（`NetflixId`、`SecureNetflixId`）。切換回應的 `Set-Cookie` 只取代這 2 個值，之後的請求都用新值。
- 新值寫回同一個登入檔（mode 600，先寫暫時檔再改名），其他欄位保留。寫入失敗時，新值留在記憶體，log 寫失敗種類。
- log 只寫 cookie 名稱，不寫值。

## 檢查程序

1. 合併前確認 PR head 是 `53c27bd2`，最新 review 的 head 也是它。分支的基底是新歷史。
2. 用 `git merge-tree` 確認和 main、PR #509、PR #513 都沒有衝突。
3. 目標任務行有 DEF-NF-PROFSW-PATH（`bd43d2d0`）後才合併。沒有用 `--force`。
4. 等 PR 的 Actions 通過。確認 `git log origin/main..main` 的作者都是 `wusung`。
5. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 512`。
6. 在合併 log 找 PR 列出的 8 個新測試。
7. 執行 `tools/release.py pick 0.13.0 1b4f098f ec48c62a`，再執行 `tools/release.py rc 0.13.0`。
8. 執行 `tools/regress.sh`。新版是合併後的執行檔，基準是 DEF-WHEEL-SLOW 的 regress。

切換要真的 Netflix 帳號，假資料不送這個請求。platform 沒有讀登入檔。實際切換由 qa 用租約驗收。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| build、test、clippy | `tools/issue.py merge 512`（platform-merge） | 都通過。合計 passed 1140＋30＝1170，failed 0（多 8 個）。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-512.log` |
| 新測試 | 第 6 步 | 8 個都是 `ok`：`switch_web_answer_replaces_and_saves_cookies`、`switch_answer_decides_success`、`switch_without_set_cookie_checks_the_profile`、`cookie_save_failure_keeps_new_cookies_and_logs_the_kind`、`cookie_save_causes_no_repeated_switch_or_reload`、`cookies_clones_share_the_session`、`set_cookie_values`、`save_session_cookies_keeps_fields_and_reports_kinds` |
| rc.2 | 第 7 步 | `v0.13.0-rc.2` @ `0c4e0dbc`，build／test PASS（1140＋30 passed） |
| regress | 第 8 步 | `summary pass=16 diff=0` |
| PR 的 Actions | `gh pr checks 512` | `linux` pass（8m2s），`windows` pass（5m13s） |
| 合併與 push | 同 build | `MERGED PR #512` 為 `ec48c62a`，已 push main。作者都是 `wusung`。issue #504 已關閉 |

## 其他

- 合併時 `lowload=1`（`load_max` 11.36）。
- 第 1 次的報告是 `docs/test-reports/DEF-NF-PROFSW-PATH.md`（PR #506）。
- 已刪除 worktree `../wt/DEF-NF-PROFSW-PATH-redo-swe-243/`，分支保留。
