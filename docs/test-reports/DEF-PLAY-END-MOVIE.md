# 測試報告：DEF-PLAY-END-MOVIE

- **Issue／PR：** issue #278，PR #281（head `fbbfe23`）
- **Review：** PASS（issue #278 lead 留言）
- **合併 commit：** `1a6dbb1`（`tools/issue.py merge 281`）
- **版號線：** v0.5.0
- **日期：** 2026-12-17

## 改動檔案（合併 commit 相對 main）

```
 docs/usage.md      |  26 +++++++--
 src/browse.rs      |  69 +++++++++++++++++++++--
 src/player_next.rs |  10 +++-
 src/ui.rs          | 161 +++++++++++++++++++++++++++++++++++++++++++++++++++++
```

在選片視窗中，電影播完後顯示播完畫面。畫面是黑底，只有「返回瀏覽（Esc）」1 個按鈕。影集最後一集播完時，回到詳細頁。

## 檢查程序

1. 合併前確認 PR head 是 `fbbfe23`。`git merge-tree` 對 main 沒有衝突。
2. 合併經 `tools/lowload.sh --max 99 --hold 1` 取得 `nfperf.lock` 後執行（等待 1 s），再執行 `tools/issue.py merge 281`。
3. 從 `../wt/platform-merge` 複製執行檔。它的 `src` 和合併 commit 相同。
4. 用主 tree 的 `tools/headless.sh` 執行 `browse --fake tests/fixtures/browse`。暫時的 `HOME` 與 `XDG_*`，`OMNIPLAY_NO_AUDIO=1`。
5. 電影用「繼續觀看」第 4 張（81065）。它的 bookmark 是 1140 s，Sintel 只有 888 s，所以開始後約 2 s 播完。開啟的腳本是 `2:key=enter;4:key=right;4.3:key=right;4.6:key=right;5.5:key=enter;7:key=enter`。
6. 前次執行檔（DEF-DSN-PROGRESS-400 合併後）與新執行檔跑同樣 5 個腳本，比較結果。
7. 用 `tools/regress.sh` 比較新執行檔與前次結果。

## 結果

| 項目 | 播完後的腳本 | 前次 | 改後 |
|---|---|---|---|
| 播完畫面 | 無 | `ended (last frame stays; play button = replay)`，停在最後一格 | 和 `ended` 同一個時間印 `post-play screen shown pos=887.959`。截圖是黑底，左上只有「← 返回瀏覽（Esc）」 |
| 60 秒不操作 | 播完後約 1 s 與 61 s 各截 1 張 | 不適用 | 2 張截圖逐位元組相同（`cmp`）。這段時間沒有 `playing id`，沒有 `page=details` |
| 點「返回瀏覽」 | `72:tap=105,36` | 點到播放畫面的「返回」鈕，回到詳細頁 | `post-play screen left via=post-play-click shown_s=62.9`。`t=72.072 play end id=81065 via=post-play-click license released release_ms=18`，同一個時間 `page=details back from play`。截圖是 81065 的詳細頁 |
| `Esc` | `12:key=escape` | `via=Esc`，回到詳細頁 | `post-play screen left via=Esc`，`t=12.009 play end … license released`，`page=details back from play` |
| Enter | `12:key=enter` | 沒有動作，到 t=14 的 `Esc` 才離開 | `post-play screen left via=post-play-Enter`，`t=12.007 play end … license released`，回到詳細頁 |
| `Q` | `12:key=q` | 回到詳細頁，程式沒有結束，到時間上限（結束碼 124） | `t=12.008 play end id=81065 via=quit license released`，`quit via=Q (post-play screen)`，結束碼 0 |
| 其他按鍵 | `space`、`right`、`left`、`c`、`a` | `space` 從 0 s 重播（`ended state left pos=0.000s`） | 都沒有動作。截圖和播完時相同（`cmp`）。t=15 的 `Esc` 回到詳細頁 |

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| build、test、clippy | `tools/issue.py merge 281`（platform-merge） | 都通過。lib 720 passed，4 ignored，0 failed（前次 717）。`omniplay` 執行檔 23 passed。log `docs/test-reports/.merge-PR-281.log` |
| 新測試 | 同上 | `ui::tests::end_of_title`、`ui::tests::post_play_keys`、`browse::tests::post_play_back_to_details`、`player_next::tests::next_at_the_end` 都是 ok |
| 合併與 push | 同上 | `MERGED PR #281 (DEF-PLAY-END-MOVIE) as 1a6dbb1; pushed main` |
| log | 10 次執行 | `panic` 0 行。改後 5 次的結束碼都是 0 |
| regress | `tools/regress.sh --bin <新> --base <前次>` | `summary pass=16 diff=0`。`load_max` 是 16.66 |
| 執行檔大小 | `ls -l` | 前次 30766800 bytes，改後 30784960 bytes，多 18160 bytes |

## 沒有驗證的項目

- 影集最後一集播完回到詳細頁、影集換集不變：只看 PR #281 的結果與單元測試 `next_at_the_end`。
- 影集播 60 秒後返回再播、「繼續觀看」的開始位置（驗收 2）：只看 PR #281 的結果。
- 真實服務的播完行為：由 qa 用真實帳號實測。
