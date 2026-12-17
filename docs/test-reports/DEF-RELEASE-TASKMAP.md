# 測試報告：DEF-RELEASE-TASKMAP

- **Issue／PR：** issue #345，PR #346（head `3c377b97`）
- **Review：** PASS（issue #345 lead 留言）
- **合併 commit：** `8b4835f6`（`tools/issue.py merge 346 --force`）
- **版號線：** 不屬於任何版本。這是開發工具的修正。lead 在 issue #345 同意用 `--force` 合併，不 pick 到 release 線（`release.py` 從主 tree 執行）
- **日期：** 2026-12-18

## 改動檔案（合併 commit 相對 main）

```
 docs/workflow/release.md |  3 ++-
 tools/release.py         | 47 ++++++++++++++++++++++++++++++++++++---------
 tools/test_release.py    | 50 +++++++++++++++++++++++++++++++++++++++++++++++-
```

`tools/release.py` 的 2 個修正：

- (A) `task_report()`：next.md 有該版的列時，rc 報告的任務一行用 next.md 的清單。合併紀錄與 2 個差集另列，只供參考。沒有該列時照舊用合併紀錄，並寫出來源。
- (B) `tilde_text()`：cargo 的輸出逐行把家目錄換成 `~` 再寫進 log。

## 檢查程序

1. 合併前確認 PR head 是 `3c377b97`，分支的基底是新歷史（`c895a66` 是它的祖先）。`git merge-tree` 對 main 沒有衝突。PR 的 Actions（`linux`、`windows`）都通過。
2. 合併前確認 `git log origin/main..main` 的作者都是 `wusung`。
3. 合併經 `tools/lowload.sh --max 99 --hold 1` 取得 `nfperf.lock` 後執行，再執行 `tools/issue.py merge 346 --force`。
4. 在主 tree 執行 `python3 -I tools/test_release.py`。
5. 用 PR 的乾跑腳本，在主 tree 對 `release/v0.5.0` 呼叫 `check_base` 與 `task_report`。不 build、不打 tag、不 push。
6. 用 `tilde_text()` 換 3 行文字：行中有家目錄、行首有家目錄、家目錄名稱後面直接接其他字元。
7. 執行 `python3 -I tools/release.py promote 0.5.0 --check`，確認沒有錯誤。

只改 `tools/` 與文件，執行檔不變，所以不跑 regress。

## 結果

| 驗收條件 | 指令或步驟 | 結果 |
|---|---|---|
| 1. 單元測試 | `tools/test_release.py` | `Ran 27 tests`，`OK`（前次 23 個） |
| 2. 乾跑任務清單 | 第 5 步 | `base=v0.4.0 head=a5726faa0 tasks=42 merged=45`。任務一行標明 `任務（next.md）` |
| 2. 只在 next.md | 同上 | `UX-DETAILS UX-HOME DEF-NAVBAR-HIGHLIGHT` |
| 2. 只在合併紀錄 | 同上 | 3 個 `-redo` 分支，與 `BRAND-ICONS-BLUE`、`TD-DEBUG-TEST-DELTA`、`TD-ISSUE-PATH-GUARD` |
| 1. log 的路徑 | 第 6 步 | 行中與行首的家目錄都換成 `~/`。名稱後面接其他字元的那行不換 |
| promote 檢查 | 第 7 步 | `PROMOTE WAIT`（等 backlog 的判定與 changelog），沒有錯誤 |
| 3. PR 的 Actions | `gh pr checks 346` | `linux` pass（3m21s），`windows` pass（1m48s） |
| build、test、clippy | `tools/issue.py merge 346 --force`（platform-merge） | 都通過。lib 824 passed，4 ignored，0 failed（前次 824）。log `docs/test-reports/.merge-PR-346.log` |
| 合併與 push | 同上 | `MERGED PR #346 (DEF-RELEASE-TASKMAP) as 8b4835f6; pushed main`。作者都是 `wusung` |

PR 的乾跑結果是 41 個任務、只在 next.md 2 個。之後 pm 在 next.md 的 0.5.0 列加了 DEF-NAVBAR-HIGHLIGHT，所以 platform 的結果是 42 個、只在 next.md 3 個。DEF-NAVBAR-HIGHLIGHT 經 `git merge --ff-only` 進 release 線（lead 決定 117），沒有合併紀錄，所以只在 next.md。

## 其他

- 下一次出 rc 後，platform 確認 `docs/releases/<版本>.log` 沒有家目錄的完整路徑。確認後停止手動替換。
- qa 不用實測：只改 `tools/` 與文件。
