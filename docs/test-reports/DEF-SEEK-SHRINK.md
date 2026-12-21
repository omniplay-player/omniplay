# 測試報告：DEF-SEEK-SHRINK

- **Issue／PR：** issue #383，PR #384（head `1d6650dc`）
- **Review：** PASS（issue #383 lead 留言）
- **合併 commit：** `d214d464`（`tools/issue.py merge 384`）
- **版號線：** v0.6.0（pm 在 `7126b569` 加進目標任務）
- **日期：** 2026-12-19

## 改動檔案（合併 commit 相對 main）

```
 src/engine.rs    | 19 ++++++++++++++++++-
 src/ui.rs        | 13 ++++++++++++-
 src/video_out.rs | 49 +++++++++++++++++++++++++++++++++++++++++++++++--
```

畫面的矩形用主檔的顯示尺寸計算，不用目前貼圖的像素尺寸。跳轉後的低解析度片段拉伸到同一個矩形內。`NFVIEW_UI_LAYOUT=1` 時，矩形改變就印 `[ui] layout video rect=... tex=...`。

## 檢查程序

1. 合併前確認 PR head 是 `1d6650dc`，分支的基底是新歷史（`c895a66` 是它的祖先）。`git merge-tree` 對 main 沒有衝突。PR 的 Actions（`linux`、`windows`）都通過。
2. 確認任務已在 `docs/releases/next.md` 的 0.6.0 目標任務（`7126b569`）。
3. 合併前確認 `git log origin/main..main` 的作者都是 `wusung`。
4. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 384`。
5. 從 `../wt/platform-merge` 複製執行檔。它的 `src`、`tests`、`Cargo.*` 和合併 commit 相同。
6. 用新執行檔播 Sintel：`test-play 22`。
   - 指令加主 tree 的 `tools/headless.sh`，設 `NFVIEW_UI_LAYOUT=1`，視窗 1280×720。
   - 用暫時的 `HOME` 與 3 個 XDG 變數。
   - 腳本在 t=8 與 t=14 各按 1 次右鍵。
7. 用 `tools/regress.sh` 比較新執行檔與前次結果（DEF-CARD-HOVER-JANK 合併後）。

只用公開測試內容（Sintel）。platform 沒有播 Netflix 或 Disney+。

## 結果

第 6 步的 log：

```
[engine] seek lowres: 854x364 file for the first fragment after a seek (main 1920x818); key check after the license
[ui] layout video rect=0,87,1280,545 tex=1920x818
[ui] t=8.003 seek via=right target=16.170 from=6.170
[engine] seek lowres=on generation 1: fragment 5 from the 364p file, then the main file
[ui] layout video rect=0,87,1280,545 tex=854x364
[engine] seek lowres end generation 1: back to 1920x818 at pts=20.000s, 4113.2 ms after the seek
[ui] layout video rect=0,87,1280,545 tex=1920x818
[ui] t=14.001 seek via=right target=31.649 from=21.649
[engine] seek lowres=on generation 2: fragment 8 from the 364p file, then the main file
[ui] layout video rect=0,87,1280,545 tex=854x364
[engine] seek lowres end generation 2: back to 1920x818 at pts=32.000s, 1072.0 ms after the seek
[ui] layout video rect=0,87,1280,545 tex=1920x818
cdm: nonmono=0 decode_errors=0
```

判讀：2 次跳轉都是 `lowres=on`。`tex` 有 854x364 與 1920x818 2 種，`rect` 都是 `0,87,1280,545`。Sintel 的 2 個檔比例相同，所以這一步只確認 log 與流程。比例不同的情形，由單元測試與 qa 的 Netflix 實測確認。

| 驗收條件 | 指令或步驟 | 結果 |
|---|---|---|
| 1. 單元測試 | `cargo test` | `picture_rect_uses_the_display_size`、`fit_rect_letterbox_and_pillarbox` 都是 ok |
| 1. Sintel 跳轉 2 次 | 第 6 步 | 見上方。結束碼 0，`panic` 0 行 |
| 2. Netflix 實測 | qa | 由 lead 發租約，視窗與全螢幕各跳轉 5 次 |
| 3. build、test、clippy | `tools/issue.py merge 384`（platform-merge） | 都通過。lib 887 passed，4 ignored，0 failed（前次 886）。`omniplay` 執行檔 24 passed。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-384.log` |
| 3. regress | 第 7 步 | `summary pass=16 diff=0`。`load_max` 是 26.74 |
| 3. PR 的 Actions | `gh pr checks 384` | `linux` pass（3m22s），`windows` pass（1m42s） |
| 合併與 push | 同條件 3 | `MERGED PR #384 (DEF-SEEK-SHRINK) as d214d464; pushed main`。作者都是 `wusung` |
| 執行檔大小 | `ls -l` | 前次 31318792 bytes，改後 31323416 bytes |

## qa 實測時注意

- 每次跳轉都要有 `seek lowres=on`，`[ui] layout video` 的 `rect` 都不變。
- 跳轉後 0.4 秒截圖，畫面寬度和跳轉前相同。
- 另外確認畫面的長寬比正確（review 的觀察）。

## 其他

- swe-195 的 worktree 已刪除（分支保留）。它的 scratchpad 沒有 build 產物，不用清理。
