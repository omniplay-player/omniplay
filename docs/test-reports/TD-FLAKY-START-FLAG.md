# 測試報告：TD-FLAKY-START-FLAG

- **Issue／PR：** issue #334，PR #336（head `939e40f`）
- **Review：** PASS（issue #334 lead 留言）
- **合併 commit：** `5a5591c3`（`tools/issue.py merge 336 --force`）
- **版號線：** 不列版本（技術債）。lead 同意用 `--force` 跳過版本範圍檢查
- **日期：** 2026-12-17

## 改動檔案（合併 commit 相對 main）

```
 src/browse.rs | 22 ++++++++++++++++++----
```

只改 `src/browse.rs` 的 `#[cfg(test)]` 模組。產品程式與執行檔不變。

根因在測試：測試在開始播放後立刻取消。負載高時，取消比 start 執行緒進入假來源早。執行緒不等 `tx`，直接結束。下一次開始播放看到執行緒已結束，就開新的 start，所以 `Waiting` 的斷言失敗。

修正：新增 `gated_app()`，假來源進入時送 1 則 `entered` 訊息。3 個 `start_flag_*` 測試在取消前先等這則訊息（逾時 10 秒）。沒有加重試、沒有放寬斷言、沒有固定的 sleep。

## 檢查程序

1. 合併前確認 PR head 是 `939e40f`，分支的基底是新歷史（`c895a66` 是它的祖先）。`git merge-tree` 對 main 沒有衝突。PR 的 Actions（`linux`、`windows`）都通過。
2. 合併前確認 `git log origin/main..main` 的作者都是 `wusung`。
3. 任務不在 0.6.0 的目標任務。lead 同意 `--force`。
4. 合併經 `tools/lowload.sh --max 99 --hold 1` 取得 `nfperf.lock` 後執行，再執行 `tools/issue.py merge 336 --force`。
5. 從 platform-merge 複製 release 的 lib 測試執行檔。16 個程序並行，每個執行 50 次 `start_flag --test-threads=64`，用暫時的 `HOME` 與 3 個 XDG 變數。
6. 依 issue 的驗收條件 4，只改測試時不跑 regress。

## 結果

| 驗收條件 | 指令或步驟 | 結果 |
|---|---|---|
| 1. 根因說明 | PR #336 內文 | 有。根因在測試，產品程式的行為正確 |
| 2. 重現 | swe 的量測（PR 內文） | 改前 1600 次失敗 35 次，改後 1600 次失敗 0 次。load 約 33～35 |
| 3. debug 全量 20 次 | swe 的量測（PR 內文） | 20 次都是 `811 passed; 0 failed` |
| 3. platform 的重複執行 | 第 5 步 | 800 次都是 `4 passed; 0 failed`。開始時 load 5.09，結束時 10.00。負載比 swe 的量測低 |
| 4. build、test、clippy | `tools/issue.py merge 336 --force`（platform-merge） | 都通過。lib 813 passed，4 ignored，0 failed（前次 813）。`omniplay` 執行檔 24 passed。clippy 用 `-D warnings` 通過。4 個 `start_flag_*` 都是 ok。log `docs/test-reports/.merge-PR-336.log` |
| 4. PR 的 Actions | `gh pr checks 336` | `linux` pass（3m20s），`windows` pass（1m45s） |
| 合併與 push | 同條件 4 | `MERGED PR #336 (TD-FLAKY-START-FLAG) as 5a5591c3; pushed main`。作者都是 `wusung` |

## 其他

- qa 不用實測：這個改動只影響單元測試。
- swe-172 的 scratchpad 沒有 `target/` 與執行檔，不用清理。
