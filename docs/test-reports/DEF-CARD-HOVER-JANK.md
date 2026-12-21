# 測試報告：DEF-CARD-HOVER-JANK

- **Issue／PR：** issue #381，PR #382（head `d6fc8e31`）
- **Review：** PASS（issue #381 lead 留言）
- **合併 commit：** `ce4a0246`（`tools/issue.py merge 382`）
- **版號線：** v0.6.0（pm 在 `37329bf2` 加進目標任務）
- **日期：** 2026-12-19

## 改動檔案（合併 commit 相對 main）

```
 docs/design/DEF-CARD-HOVER-JANK.md |  49 +++++++++++
 src/browse.rs                      |   1 +
 src/browse_home.rs                 | 168 +++++++++++++++++++++++++++----------
```

卡片展開時，下半部和圖片一起展開，不透明度等於展開的比例 `t`。影集的目前集讀取中時，保留集名的行，進度條不移動。`CARD_WAIT`、`CARD_GROW` 不變。完全展開前，按鈕不接受點選。

## 檢查程序

1. 合併前確認 PR head 是 `d6fc8e31`，分支的基底是新歷史（`c895a66` 是它的祖先）。`git merge-tree` 對 main 沒有衝突。PR 的 Actions（`linux`、`windows`）都通過。
2. 確認任務已在 `docs/releases/next.md` 的 0.6.0 目標任務（`37329bf2`）。
3. 合併前確認 `git log origin/main..main` 的作者都是 `wusung`。
4. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 382`。
5. 從 `../wt/platform-merge` 複製執行檔。它的 `src`、`tests`、`Cargo.*` 和合併 commit 相同。
6. 照 PR 的條件準備假資料：
   - 複製 `tests/fixtures/browse`。
   - 「繼續觀看」排把 89302（影集）移到第 2 張，首頁進度設 `[600, 3540]`。
   - `config.json` 的 `delay_ms` 設 800。
7. 用新執行檔執行 `browse --fake` 2 次。指令加主 tree 的 `tools/headless.sh`，設 `NFVIEW_UI_LAYOUT=1` 與 `OMNIPLAY_NO_AUDIO=1`，用暫時的 `HOME` 與 4 個 XDG 變數。腳本是 `1.5:key=enter;4:hover=397,550;4.52:shot=grow150.png;4.85:shot=full.png;5.8:shot=ready.png;6.2:key=q`。
8. 用 `tools/regress.sh` 比較新執行檔與前次結果（TD-NF-FETCHMORE-ID 合併後）。

只用假資料。platform 沒有送服務的請求。

## 結果

第 7 步第 1 次的 log：

```
[browse] t=4.405 card open start row=0 col=1 id=89302 wait_ms=400
[browse] t=4.405 card current request service=netflix why=card ids=1
[browse] t=4.575 shot saved grow150.png 1280x720
[browse] t=4.708 card open full row=0 col=1 id=89302 ms=703 progress=true episode=false
[browse] t=4.874 shot saved full.png 1280x720
[browse] t=5.206 card current ready service=netflix ids=1 found=1
[browse] t=5.825 shot saved ready.png 1280x720
[browse] t=6.200 quit via=Q
```

截圖判讀：

- `grow150.png`：在開始展開後 170 ms。圖片下方有底色，播放、加入清單、展開 3 個按鈕都看得到。播放鈕的像素是 `(129,129,129)`，是半透明。完全展開時同一個位置是 `(255,255,255)`。下半部底色是 `(24,24,24)`，不透明。
- `full.png`：目前集還沒回來。「影集」的下一行是空白，進度條是「10 分鐘/59 分鐘」。
- `ready.png`：目前集回來後。第 2 行是「第 2 季第 4 集：卡片測試 2-4」，進度條是「19 分鐘/59 分鐘」。
- 進度條軌道（`#808080`）在 x 300～419 的列：`full.png` 是 y 671、672、673 各 120 點，`ready.png` 是 y 671、672、673 各 118 點。進度條沒有移動。少 2 點的原因是已看的白色部分變長。

| 驗收條件 | 指令或步驟 | 結果 |
|---|---|---|
| 1. `card_frame` 的外框與 `alpha` | `cargo test` | `card_frame_grows_from_tile` 是 ok |
| 1. `Pending` 與 `Ready(Some)` 的進度條 y 相同 | `cargo test` | `card_progress_line_kept_while_episode_pending` 是 ok |
| 1. 開始展開後約 150 ms 的截圖 | 第 7 步 | 見上方截圖判讀 |
| 1. 目前集晚到時，進度條 y 相同 | 第 7 步 | 2 次都是 y 671～673 |
| 1. `card open full` 的 `ms=` 在 1000 以內 | 第 7 步 | 703、700。結束碼都是 0，`panic` 0 行 |
| 1. 使用者在桌面確認 | qa | 由 qa 轉給使用者 |
| 2. build、test、clippy | `tools/issue.py merge 382`（platform-merge） | 都通過。lib 886 passed，4 ignored，0 failed（前次 884）。`omniplay` 執行檔 24 passed。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-382.log` |
| 2. regress | 第 8 步 | `summary pass=16 diff=0`。`load_max` 是 31.57 |
| 2. PR 的 Actions | `gh pr checks 382` | `linux` pass（3m28s），`windows` pass（1m55s） |
| 合併與 push | 同條件 2 | `MERGED PR #382 (DEF-CARD-HOVER-JANK) as ce4a0246; pushed main`。作者都是 `wusung` |
| 執行檔大小 | `ls -l` | 前次 31317240 bytes，改後 31318792 bytes |

## 其他

- review 的 nit：影集沒有進度、目前集又在讀取中時，保留 1 行空白。畫面不移動，不擋合併。
- design-194 的 worktree 已刪除（分支保留）。
