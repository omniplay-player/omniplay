# 測試報告：PLAY-BUFFER-BAR

- **Issue／PR：** issue #323，PR #324（head `5818f91`）
- **Review：** 第 2 次 PASS（issue #323 lead 留言）
- **合併 commit：** `7d5a769b`（`tools/issue.py merge 324`）
- **版號線：** v0.5.0
- **日期：** 2026-12-17

## 改動檔案（合併 commit 相對 main）

```
 docs/usage.md     |   4 +-
 src/engine.rs     | 142 ++++++++++++++++++++++++++++++++++++++++++++++++++++++
 src/player_bar.rs |  15 ++++--
 src/theme.rs      |   4 +-
```

進度列加上「已緩衝」的部分，畫在已播放的右邊。顏色是 rgb(211, 211, 211)。已緩衝的位置取影片與音訊的較小值，只認目前這一代。跳轉後，新的分段進來前不顯示。`[ui] layout` 行結尾加 `buffered=<秒>|none`。

## 檢查程序

1. 合併前確認 PR head 是 `5818f91`，分支的基底是新歷史（`c895a66` 是它的祖先）。`git merge-tree` 對 main 沒有衝突。PR 的 Actions（`linux`、`windows`）都通過。
2. 合併前確認 `git log origin/main..main` 的作者都是 `wusung`。
3. 合併經 `tools/lowload.sh --max 99 --hold 1` 取得 `nfperf.lock` 後執行，再執行 `tools/issue.py merge 324`。
4. 從 `../wt/platform-merge` 複製執行檔。它的 `src`、`tests`、`Cargo.*` 和合併 commit 相同。
5. 用新執行檔執行 PR 的 `test-play 20` 腳本。指令加主 tree 的 `tools/headless.sh`，用暫時的 `HOME` 與 3 個 XDG 變數，視窗 1280x720，`NFVIEW_UI_LAYOUT=1`：
   `5:key=space;6:shot=paused.png;7:key=space;9:seek=300;14:key=space;15:shot=seek.png;16:key=space`
6. 用 ImageMagick 讀 2 張截圖進度列（y=621、622）的像素。
7. 用 `tools/regress.sh` 比較新執行檔與前次結果（BRAND-ORBIT 合併後）。

只播 Sintel。platform 沒有送服務的請求。

## 結果

| 驗收條件 | 指令或步驟 | 結果 |
|---|---|---|
| 1. 單元測試 | `tools/issue.py merge 324` 的 log | `buffered_min_cases`、`buffered_pack_generation`、`buffered_pack_generation_wraps`、`view_buffered_end` 都是 ok |
| 2. 暫停時的位置 | `test-play 20`，腳本見上 | `t=5.001 pause via=space pos=3.515s`。暫停後 `buffered=12.000`，再變成 `16.000`。都大於目前位置。結束碼 0，`panic` 0 行 |
| 2. 跳轉 | 同上 | `seek to 300.000s (... generation 1)` 後先是 `buffered=none`，再依序是 `304.000`、`308.000`、`312.000`，從新的位置開始 |
| 2. 截圖 `paused.png` | y=621、622 的像素 | 已播放（白色）x 18–31，已緩衝 `LightGray`（rgb(211, 211, 211)）x 33–39，軌的底（rgb(128, 128, 128)）x 41–1202。預期的已緩衝結束點是 16/888×1184+20 = 41.3 |
| 2. 截圖 `seek.png` | 同上 | 已播放 x 21–432，已緩衝 `LightGray` x 434–439（y=622 是 435–439），軌的底 x 441–1202。預期的結束點是 316/888×1184+20 = 441.3 |
| 3. 下載行為 | 引用 PR #324 的量測 | swe 用 `strace` 數 TCP 443 的寫入，請求數 = 寫入數 − 2 × 連線數。改前與改後各 2 次，都是 7 條連線、28 個請求。platform 沒有重做這項量測 |
| 4. build、test、clippy | `tools/issue.py merge 324`（platform-merge） | 都通過。lib 789 passed，4 ignored，0 failed（前次 785，多 4 個新測試）。`omniplay` 執行檔 24 passed。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-324.log` |
| 4. regress | `tools/regress.sh --bin <新> --base <前次>` | `summary pass=16 diff=0`。`load_max` 是 15.93 |
| 合併與 push | 同條件 4 | `MERGED PR #324 (PLAY-BUFFER-BAR) as 7d5a769b; pushed main`。作者都是 `wusung` |
| 執行檔大小 | `ls -l` | 前次 31003984 bytes，改後 31011632 bytes，多 7648 bytes |

截圖在 platform 的 scratchpad：`paused.png`、`seek.png`。

## 其他

- swe-168 的 scratchpad 沒有 `target/` 與執行檔，不用清理。
