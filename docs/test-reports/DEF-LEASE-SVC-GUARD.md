# 測試報告：DEF-LEASE-SVC-GUARD

- **Issue／PR：** issue #449，PR #450（head `b2d02ba9`）
- **Review：** PASS（PR #450 的 review，head `b2d02ba9`）
- **合併 commit：** `a25d367d`（`tools/issue.py merge 450`）
- **版號線：** v0.8.0（0.7.0 切線後合併）
- **日期：** 2026-12-22

## 改動檔案（合併 commit 相對 main）

```
 src/bin/omniplay/commands/play.rs | 36 ++++++++++++++++++
 src/browse.rs                     | 55 +++++++++++++++++++++++++++
 src/browse_home.rs                | 21 +++++++++++
 src/lib.rs                        |  1 +
 src/playguard.rs                  | 98 +++++++++++++++++++++++++++++++++++++++++++++++++
 src/trailer.rs                    | 31 ++++++++++++++++
 tools/nflease.py                  |  2 +
 tools/test_nflease.py             | 22 +++++++++++
```

- 新環境變數 `OMNIPLAY_PLAY_ONLY=<服務>`。有設定時，只允許播放這個服務的片。
- 檢查放在 4 個播放進入點，在送任何請求之前：
  - 詳細頁的正片與集數。
  - 預告片。
  - 首頁的直接播放。
  - CLI `omniplay play`。
- 拒絕時印 `[play] refused service=<服務> only=<值>`，畫面顯示「無法播放：這次執行只允許播放 <值>。」。CLI 結束碼 1。
- `tools/nflease.py run` 對它啟動的程式設 `OMNIPLAY_PLAY_ONLY=<租約的服務>`。

## 檢查程序

1. 合併前確認 PR head 是 `b2d02ba9`，最新 review 的 head 也是它。分支的基底是新歷史（`c895a66` 是它的祖先）。`git merge-tree` 對 main 沒有衝突。
2. 0.7.0 已切線（`release/v0.7.0` @ `db917099`），本任務是 0.8.0。
3. review 時 `linux` check 還是 pending。等 2 個 check 都通過後才合併。
4. 合併前確認 `git log origin/main..main` 的作者都是 `wusung`。
5. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 450`。沒有用 `--force`。
6. 從 `../wt/platform-merge` 複製執行檔。它的 `src`、`tests`、`cdm`、`Cargo.*` 和合併 commit 相同。
7. 用新執行檔執行 `browse --fake tests/fixtures/browse`。
   - 指令加主 tree 的 `tools/headless.sh`，設 `NFVIEW_UI_LAYOUT=1` 與 `OMNIPLAY_NO_AUDIO=1`。
   - 視窗 1280×720。用暫時的 `HOME` 與 4 個 XDG 變數。
   - 搜尋完整片名，開詳細頁，第 10 秒按 `Enter` 播放，第 11 秒截圖。
   - g1：`OMNIPLAY_PLAY_ONLY=disney`，Netflix 的假資料「燈塔密碼 35」。
   - g2：`OMNIPLAY_PLAY_ONLY=netflix`，Disney+ 的假資料「預告測試 D+ 電影」。
   - g3：`OMNIPLAY_PLAY_ONLY=disney`，「預告測試 D+ 電影」。
   - g4：`OMNIPLAY_PLAY_ONLY=netflix`，「燈塔密碼 35」。
8. 用暫時的 `NF_LEASE_DIR` 執行 `python3 -I tools/test_nflease.py`。
9. 用 `tools/regress.sh` 比較新執行檔與前次結果（UX-TRAILER-DSN 合併後）。

只用假資料與公開測試內容。platform 沒有送服務的請求。CLI `omniplay play` 的拒絕只由單元測試檢查，platform 不對服務的 id 執行 `play`。

## 結果

第 7 步：

| 測試 | log | `play request`、`license`、`manifest` 的行數 |
|---|---|---|
| g1 | `[play] refused service=netflix only=disney` | 0 |
| g2 | `[play] refused service=disney only=netflix` | 0 |
| g3 | `play request`、`play service=disney`、`license request` | 6 |
| g4 | `play request id=95034003`、`play service=netflix`、`license request` | 8 |

- g1 的截圖：詳細頁底部顯示「無法播放：這次執行只允許播放 disney。」。
- 第 8 步：`Ran 34 tests`，`OK`。

| 驗收條件 | 指令或步驟 | 結果 |
|---|---|---|
| 播放進入點的檢查 | `tools/issue.py merge 450`（platform-merge） | `playguard::tests`、`browse::tests::play_only_guard`、`trailer::tests::play_only_guard`、`browse_home::tests::billboard_play_only_guard`、`commands::play::tests::play_only_guard` 都 ok |
| 拒絕時不送請求 | 第 7 步 g1、g2 | 0 行 |
| 允許時照常播放 | 第 7 步 g3、g4 | 和修改前相同 |
| `nflease.py run` 設環境變數 | 第 8 步 | `PlayOnly` 測試通過 |
| build、test、clippy | 同第 1 列 | 都通過。合計 passed 1089＋29＝1118，failed 0（前次 1110）。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-450.log` |
| PR 的 Actions | `gh pr checks 450` | `linux` pass（3m25s），`windows` pass（1m53s） |
| regress | 第 9 步 | `summary pass=16 diff=0`，`load_max` 是 11.04，`lowload=1`（`--max 99 --hold 1`，決定 79） |
| 合併與 push | 同第 1 列 | `MERGED PR #450` 為 `a25d367d`，已 push main。作者都是 `wusung`。issue #449 已關閉 |
| 執行檔大小 | `stat` | 前次 31994720 bytes，改後 32008856 bytes |

## 其他

- qa 下次用租約播放時，`nflease.py` 啟動的程式只能播租約的服務。播另一個服務的片會看到 `[play] refused`。
- worktree `DEF-LEASE-SVC-GUARD-swe-228` 已刪除，分支保留。swe 的 scratchpad 沒有 build 產物。
