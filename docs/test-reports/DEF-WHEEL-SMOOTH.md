# 測試報告：DEF-WHEEL-SMOOTH

- **Issue／PR：** issue #393，PR #394（head `29721749`，第 3 次 review）
- **Review：** PASS（issue #393 lead 留言）
- **合併 commit：** `1f3aa5e1`（`tools/issue.py merge 394`）
- **版號線：** v0.6.0（pm 在 `6f1e8df0` 加進目標任務）
- **日期：** 2026-12-20

## 改動檔案（合併 commit 相對 main）

```
 docs/design/UX-SMOOTH-SCROLL.md |  64 +++++-
 src/browse.rs                   |  19 +-
 src/browse_scroll.rs            | 439 +++++++++++++++++++++++++++++++++++-----
```

平滑捲動分成 2 段：

- 第 1 段是導引點：在加速度上限 `A` 內全力加速，再全力減速，速度 0 時停在目標。
- 第 2 段是畫面位置：用臨界阻尼彈簧追導引點。

直向滾輪 1 格（40 px、200 ms）時，`A` 是 6500 px/s²，`ω` 是 90 /s。數值寫在 `docs/design/UX-SMOOTH-SCROLL.md`。`[ui] scroll` 的 `pos`、`target`、`ms` 改成小數 2 位。第 2 次 review 的 NaN panic 已修正。這次合併不加慣性（決定 130 另開任務）。

## 檢查程序

1. 合併前確認 PR head 是 `29721749`，分支的基底是新歷史（`c895a66` 是它的祖先）。`git merge-tree` 對 main 沒有衝突。
2. 確認任務已在 `docs/releases/next.md` 的 0.6.0 目標任務（`6f1e8df0`）。
3. 等 PR 的 Actions（`linux`、`windows`）都通過。
4. 合併前確認 `git log origin/main..main` 的作者都是 `wusung`。
5. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 394`。
6. 從 `../wt/platform-merge` 複製執行檔。它的 `src`、`tests`、`Cargo.*` 和合併 commit 相同。
7. 用新執行檔執行 `browse --fake` 1 次，重做 PR 的驗收 (8) 與 (1)。
   - 指令加主 tree 的 `tools/headless.sh`，設 `NFVIEW_UI_LAYOUT=1` 與 `OMNIPLAY_NO_AUDIO=1`。
   - 用暫時的 `HOME` 與 4 個 XDG 變數，假資料是 `tests/fixtures/browse`。
   - 腳本和 PR 相同：t=4 滾 1 格。t=6.000 起每 33 ms 1 格，共 5 格。t=9.0 起每 100 ms 1 格，共 5 格。
   - 用相鄰的 `[ui] scroll page` 行計算速度與加速度。
8. 用 `tools/regress.sh` 比較新執行檔與前次結果（NF-AUDIO-PREF 合併後）。

只用假資料。platform 沒有送服務的請求。

## 結果

第 7 步：

| 情況 | 行數 | 最大加速度 | 停下（從開始） | 最後 1 格之後停下 | 單調 | 誤差 |
|---|---|---|---|---|---|---|
| 1 格 | 13 | 6356 px/s² | 199.95 ms | 199.9 ms | 是 | 0.00 |
| 5 格、間隔 33 ms（wheel 事件 6.003～6.154） | 25 | 6524 px/s² | 404.08 ms | 253.1 ms | 是 | 0.00 |
| 5 格、間隔 100 ms（wheel 事件 9.003～9.421） | 37 | 6418 px/s² | 601.49 ms | 183.5 ms | 是 | 0.00 |

判讀：3 種情況的加速度都 ≤ 9000 px/s²。最後 1 格之後，都在 300 ms 內停在目標，`pos` 沒有往回。1 格在 200 ms 停下，在 150～250 ms 內。

| 驗收條件 | 指令或步驟 | 結果 |
|---|---|---|
| 1. 直向 1 格 | 第 7 步 | 199.95 ms 停在目標，誤差 0.00，單調 |
| 2. 3 種情況的加速度與停下時間 | 第 7 步 | 見上表 |
| 3. REQ-UX-068 (2)～(7)、REQ-UX-069 | 引用 PR #394 的內文 | 都通過。platform 沒有重做 |
| 4. 數值寫進設計文件 | `docs/design/UX-SMOOTH-SCROLL.md` | 有 `A`、`ω`、9000 px/s²、300 ms 的表 |
| NaN 的修正 | `cargo test` | `past_at_target_no_nan`、`wheel_accel_limit_and_stop` 都是 ok。`browse_scroll` 共 20 個測試是 ok |
| 5. build、test、clippy | `tools/issue.py merge 394`（platform-merge） | 都通過。lib 894 passed，4 ignored，0 failed（前次 888）。`omniplay` 執行檔 24 passed。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-394.log` |
| 5. PR 的 Actions | `gh pr checks 394` | `linux` pass（2m53s），`windows` pass（1m56s） |
| regress | 第 8 步 | `summary pass=16 diff=0`。`load_max` 是 31.97 |
| 合併與 push | 同條件 5 | `MERGED PR #394 (DEF-WHEEL-SMOOTH) as 1f3aa5e1; pushed main`。作者都是 `wusung` |
| 執行檔大小 | `ls -l` | 前次 31326544 bytes，改後 31326808 bytes |

第 7 步的結束碼是 0，`panic` 0 行。

## 其他

- lead 提到 `browse_home::tests::bar_details_highlight` 在基底 `4d7b402d` 失敗（epaint `TexturesDelta` drop panic）。這次合併的 `cargo test` 中，這個測試是 ok。
- qa：REQ-UX-068 (1)～(8) 用 `browse --fake` headless 實測，不需要帳號。
- design-200 的 worktree 已刪除（分支保留）。它的 scratchpad 沒有 build 產物，不用清理。
