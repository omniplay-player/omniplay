# 測試報告：X1-WIN-T3P-PROBE

- **Issue／PR：** issue #471，PR #477（head `cf0468f9`）
- **Review：** PASS（head `cf0468f9`）
- **合併 commit：** `d20b2932`（`tools/issue.py merge 477`）
- **版號線：** v0.11.0（pm 在 `6ff594be` 列入目標任務）
- **日期：** 2026-12-23

## 改動檔案（合併 commit 相對 main）

```
 docs/platforms/windows/t3p-probe.md  |  54 ++++
 src/bin/omniplay/commands/mfprobe.rs | 130 +++++++-
 src/bin/omniplay/commands/mod.rs     |   2 +-
 src/msl.rs                           |  76 ++++-
 src/platform/windows.rs              |   7 +-
 src/platform/windows/mfnetflix.rs    | 235 ++++++++++++++
 src/platform/windows/mfplay.rs       | 603 +++++++++++++++++++++--------------
 src/platform/windows/nfprobe.rs      | 492 ++++++++++++++++++++++++++++
 src/trailer.rs                       |   3 +-
 tools/hooks/display_guard.py         |   6 +-
 tools/hooks/test_display_guard.py    |  20 ++
 11 files changed, 1375 insertions(+), 253 deletions(-)
```

- Windows 的 `omniplay mfprobe --netflix` 探測模式：1 次 PlayReady license 請求，播放 60 秒，再 release。
- `msl.rs` 加 `Client`（UA、browsername、drmType、drmVersion、profiles）。Linux 用 `Client::linux()`，值和原本相同。
- hook：Windows 上沒有 `--fake` 的 `mfprobe --netflix` 要 Netflix 租約。

## 檢查程序

1. 合併前確認 PR head 是 `cf0468f9`，最新 review 的 head 也是它。分支的基底是新歷史。
2. 依交接單的順序，從 origin/main 依序模擬合併 6 個 PR。`git merge-tree` 都沒有衝突，`display_guard.py` 也是自動合併。
3. pm 在 `6ff594be` 列入目標任務後才合併。沒有用 `--force`。
4. 確認 PR 的 Actions（`linux`、`windows`）都通過。確認 `git log origin/main..main` 的作者都是 `wusung`。
5. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 477`。
6. 確認 platform-merge 的 `src`、`tests`、`cdm`、`Cargo.*` 和合併 commit 相同，再複製執行檔。
7. 用 `tools/regress.sh` 比較本次的執行檔與 X1-WIN-SL3000 的結果。
8. 6 個 PR 都合併後，在主 tree 執行 `python3 -I tools/hooks/test_display_guard.py`。

探測模式只在 Windows 上編譯。platform 不播 Netflix，所以沒有實跑探測模式。Linux 上的影響範圍是 `msl.rs` 與 `trailer.rs`，用單元測試與 regress 確認。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| build、test、clippy | `tools/issue.py merge 477`（platform-merge） | 都通過。合計 passed 1117＋30＝1147，failed 0（前次 1133，新增 14 個）。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-477.log` |
| regress | 第 7 步 | `summary pass=16 diff=0`，`lowload=1` |
| hook 測試 | 第 8 步 | `Ran 65 tests`，`OK` |
| PR 的 Actions | `gh pr checks 477` | `linux` pass（3m50s），`windows` pass（2m7s） |
| 合併與 push | 同 build | `MERGED PR #477` 為 `d20b2932`，已 push main。作者都是 `wusung`。issue #471 已關閉 |

## 其他

- 沒有 `--fake` 的探測路徑還沒有實跑。PR 說明列了 3 項不確定的值，要在 home 實測時確認。
- 合併時 `lowload=0`（`load_max` 20.28）。build、test、clippy 仍然通過。
- swe 與 review 的 tab 在 home，platform 沒有關。
