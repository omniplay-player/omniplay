# qa 報告：TD-MERGE-DEBUG-TEST

- **Issue：** #490（PR #491）
- **合併 commit：** `9cf075ac`（0.12.0）。測試報告 commit `4ed2bcaf`。
- **日期：** 2026-12-23
- **方式：** 跑 `tools/test_issue.py`。用替身取代 `gh`，黑箱檢查 `linux_ci`。對 GitHub 只用唯讀的 `gh pr view`、`gh pr checks`、`gh run view`，沒有合併、push 或寫入。
- **判定：** PASS

## 結果

| 條件 | 步驟 | 結果 |
|---|---|---|
| 1. CI 加 debug 測試 | `.github/workflows/build.yml` 的 linux job 在 `cargo test --release --locked` 之後多 1 步 `cargo test --locked`，其他步驟與 windows job 不變。PR #491 的 CI（run 51254474026）linux job 有 `Run cargo test --locked`，結果 success | PASS |
| 2. 合併前檢查 linux check | 見下方黑箱，12 個案例都符合 | PASS |
| 3. 用目前的 head | head 和審查時的 commit 不同時拒絕：`changed after review` | PASS |
| 4. 5 個測試 | `test_issue.py` 新增 6 個：通過、失敗、還在跑、沒有 check、`--force` 仍然檢查，另加較新 head 的 check 不採用 | PASS |
| 5. 測試通過 | 主 tree 執行 `python3 -I -B tools/test_issue.py`：`Ran 19 tests`，`OK` | PASS |
| 6. 不打真的 GitHub | 測試與黑箱都替換 `gh`；黑箱腳本沒有呼叫合併與 push | PASS |

### 黑箱：`linux_ci`（`gh` 替換成固定的 JSON）

| 案例 | 結果 |
|---|---|
| linux 成功 | 通過 |
| linux 成功、windows 失敗 | 通過（windows 不影響） |
| linux 失敗、取消 | 拒絕，訊息寫 `linux check FAILURE`、`CANCELLED` |
| linux 執行中、排隊中 | 拒絕，訊息寫「等 CI」與狀態 |
| 沒有 check、`statusCheckRollup` 是 null、只有 windows | 拒絕：`has no linux check` |
| 名稱是 linux 的 `StatusContext`（不是 `CheckRun`） | 拒絕：`has no linux check` |
| 2 個 linux check，1 個失敗 | 拒絕：`FAILURE` |
| head 和審查的 commit 不同 | 拒絕：`changed after review` |

- 拒絕時 `c_merge` 呼叫 `die`，結束碼 1。
- `--force` 不略過：`linux_ci` 在 `--force` 的分支之前呼叫，`test_force_still_checks` 通過。

### 真的 PR（唯讀）

- `linux_ci(491, <head>)` 與 `linux_ci(489, <head>)` 都回傳 None（通過）。
- `gh pr checks 491`：`linux pass`、`windows pass`。

## v0.12.0-rc.1 重測

- **版本：** v0.12.0-rc.1（`f0e67469`）
- 在 `release/v0.12.0` 的暫時 worktree 執行 `python3 -I tools/test_issue.py`：`Ran 19 tests`，`OK`。
- 同一個 worktree 的 `.github/workflows/build.yml`：linux job 在 `cargo test --release --locked`（第 40 行）之後有 `cargo test --locked`（第 42 行）。windows job 只有 `cargo build --release --locked`，和合併時相同。
- `9cf075ac` 到 `f0e67469` 之間，`tools/` 與 `.github/` 沒有改動。
- 判定：PASS。
