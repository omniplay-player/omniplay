# 測試報告：UX-WIN-CDM-ERROR

- **Issue／PR：** issue #457，PR #460（head `78280d70`）
- **Review：** PASS（PR #460 的 review，head `78280d70`）
- **合併 commit：** `33c61dff`（`tools/issue.py merge 460`）
- **版號線：** v0.10.0（0.9.0 切線後合併，0.10.0 候補）
- **日期：** 2026-12-23

## 改動檔案（合併 commit 相對 main）

```
 docs/design/UX-WIN-CDM-ERROR.md         | 82 +++++++++++++++++++++++++++++++
 src/bin/omniplay/commands/test_audio.rs |  2 +-
 src/bin/omniplay/commands/test_hls.rs   |  2 +
 src/bin/omniplay/commands/test_play.rs  |  5 +-
 src/bin/omniplay/commands/test_seek.rs  |  5 +-
 src/bin/omniplay/commands/test_video.rs |  2 +-
 src/cdm.rs                              | 85 +++++++++++++++++++++++++++++++--
 src/engine.rs                           |  2 +-
 src/platform/windows.rs                 | 37 +++++++++++++-
```

- Windows 建置的 CDM 路徑改成回傳錯誤（`NoCdm`），不在 `src/cdm.rs` 結束程式（REQ-XPL-030 (7e)）。
- `browse` 照舊在 stderr 印 1 行錯誤，再顯示開始失敗的畫面。按 `Esc` 回到播放前的畫面（(7a)～(7c)）。
- 其他指令遇到 CDM 內容時，照舊印 1 行錯誤，結束碼 1（(7d)）。指令端改用 `load_or_exit`、`check_or_exit`。
- Linux 版的行為不變。

## 檢查程序

1. 合併前確認 PR head 是 `78280d70`，最新 review 的 head 也是它。分支的基底是新歷史（`c895a66` 是它的祖先）。`git merge-tree` 對 main 沒有衝突。
2. 0.9.0 已切線並出正式版（`v0.9.0` @ `bda335d7`）。本任務是 0.10.0 的候補，lead 指示直接合併。
3. 確認 PR 的 Actions（`linux`、`windows`）都通過。Windows 建置以 `windows` job 為準（決定 147 第 3 點）。
4. 合併前確認 `git log origin/main..main` 的作者都是 `wusung`。
5. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 460`。沒有用 `--force`。
6. 從 `../wt/platform-merge` 複製執行檔。它的 `src`、`tests`、`cdm`、`Cargo.*` 和合併 commit 相同。
7. 比較 base 與 new 的 `test-play 20`。
   - base 是 DEF-DSN-EPISODE-ROW 合併後的執行檔（`0ad43cbc`）。之後到本次合併前，main 只改了文件。
   - 指令加主 tree 的 `tools/headless.sh`，設 `OMNIPLAY_NO_AUDIO=1`，用暫時的 `HOME` 與 4 個 XDG 變數。內容是公開測試內容 Sintel。
8. 用 `tools/regress.sh` 比較新執行檔與前次結果（DEF-DSN-EPISODE-ROW 合併後）。

只用公開測試內容。platform 沒有送服務的請求。Windows 的畫面與結束碼（(7a)～(7d)）由 home 的 win-lead 實機驗收（決定 150）。

## 結果

第 7 步：

| 項目 | base | new |
|---|---|---|
| 結束碼 | 0 | 0 |
| `frames` | `shown=481 dropped=0`，`avg_fps=23.40` | `shown=481 dropped=0`，`avg_fps=23.41` |
| `sync` | `n=457 mean=-0.6ms p95=1.1ms` | `n=457 mean=-0.6ms p95=1.1ms` |
| `cdm` | `nonmono=0 decode_errors=0` | `nonmono=0 decode_errors=0` |

| 驗收條件 | 指令或步驟 | 結果 |
|---|---|---|
| (7e) 不在 CDM 路徑結束程式 | review，單元測試 `cdm::tests::no_cdm_text_and_check` | ok |
| Linux 版不變：`test-play 20` | 第 7 步 | 和 base 相同 |
| Windows 建置 | `gh pr checks 460` | `windows` pass（2m8s） |
| build、test、clippy | `tools/issue.py merge 460`（platform-merge） | 都通過。合計 passed 1100＋29＝1129，failed 0（前次 1127）。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-460.log` |
| PR 的 Actions | `gh pr checks 460` | `linux` pass（4m5s），`windows` pass（2m8s） |
| regress | 第 8 步 | `summary pass=16 diff=0`，`load_max` 是 11.24，`lowload=1`（`--max 99 --hold 1`，決定 79） |
| 合併與 push | 同 build | `MERGED PR #460` 為 `33c61dff`，已 push main。作者都是 `wusung`。issue #457 已關閉 |
| 執行檔大小 | `stat` | 前次 32505408 bytes，改後 32476016 bytes |

## 其他

- 合併時 `lowload` 等了 572 秒，最後 `lowload=0`（`load_max` 27.34）。build、test、clippy 仍然通過。
- review 的 3 個註記不擋合併：
  - nfpoc、bench 等工具在 Windows 上的錯誤文字從 `error:` 變成 `Error:`。
  - `test-play` 遇到 init 段有加密訊號的內容時，印 `playback stopped`。
  - 2 種情況的結束碼都是 1。
- worktree `UX-WIN-CDM-ERROR-design-232` 已刪除，分支保留。
