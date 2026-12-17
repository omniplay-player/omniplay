# 測試報告：UX-STYLE-PLAYER

- **Issue／PR：** issue #316，PR #318（head `3457d0b`）
- **Review：** 第 2 次 PASS（issue #316 lead 留言）
- **合併 commit：** `8d46be37`（`tools/issue.py merge 318`）
- **版號線：** v0.5.0
- **日期：** 2026-12-17

## 改動檔案（合併 commit 相對 main）

```
 docs/design/UX-STYLE-PLAYER.md | 163 ++++++++++++++++
 docs/usage.md                  |  21 ++-
 src/player_bar.rs              | 414 +++++++++++++++++++++++++++--------------
 src/player_next.rs             |  36 ++--
 src/theme.rs                   | 221 +++++++++++++++++-----
 src/ui.rs                      |   6 +-
```

播放器控制列改成 REQ-STY-008 的樣式：上列是進度列與剩餘時間，下列是圖示按鈕。寬版（視窗寬 1600 以上）與窄版各用 1 組數值。返回鍵改成箭頭圖示。圖示都用向量形狀畫，沒有圖片檔。

## 檢查程序

1. 合併前確認 PR head 是 `3457d0b`，分支的基底是新歷史（`c895a66` 是它的祖先）。`git merge-tree` 對 main 沒有衝突。
2. 合併前確認 `git log origin/main..main` 的作者都是 `wusung`。
3. 合併經 `tools/lowload.sh --max 99 --hold 1` 取得 `nfperf.lock` 後執行，再執行 `tools/issue.py merge 318`。
4. 從 `../wt/platform-merge` 複製執行檔。它的 `src`、`tests`、`Cargo.*` 和合併 commit 相同。
5. 用新執行檔執行 PR #318 的 3 個 `NFVIEW_UI_LAYOUT=1` 檢查。指令都加主 tree 的 `tools/headless.sh`，用暫時的 `HOME` 與 3 個 XDG 變數：
   - `test-play 20`，`OMNIPLAY_WINDOW_SIZE=1888x951`（寬版）。
   - `test-play 20`，`OMNIPLAY_WINDOW_SIZE=1248x591`（窄版）。
   - `browse --fake tests/fixtures/browse` 播 1 集影集，寬版。
6. `test-play 30`（寬版）用 `tap=` 依序點每個按鈕。
7. 用 `tools/regress.sh` 比較新執行檔與前次結果（TD-SCRUB-USERNAME 合併後）。

只播 Sintel。platform 沒有送服務的請求。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| build、test、clippy | `tools/issue.py merge 318`（platform-merge） | 都通過。lib 782 passed，4 ignored，0 failed（前次 780）。`omniplay` 執行檔 24 passed。log `docs/test-reports/.merge-PR-318.log` |
| 合併與 push | 同上 | `MERGED PR #318 (UX-STYLE-PLAYER) as 8d46be37; pushed main`。`c895a66` 之後的 16 個 commit，作者與提交者都是 `wusung` |
| 單元測試 | `width_band`、`player_bar_style`、`bar_hide_wait`、`time_format`、`bar_title_text` | 都是 ok |
| 寬版 layout | `test-play`，1888x951 | `play=20,877..64,921`（44×44），間距 38，音軌與字幕左邊 68，按鈕列下邊 30，`track_h=4`，`knob=15`，`font_time=16`，`font_title=20`。和 PR 的 layout 行相同 |
| 窄版 layout | `test-play`，1248x591 | `play=16,532..51,567`（35×35），間距 30，音軌與字幕左邊 54，按鈕列下邊 24，`track_h=3`，`knob=12`，`font_time=12.8`，`font_title=16`。和 PR 的 layout 行相同 |
| 影集的播放器 | `browse --fake`，寬版 | `back=30,30..74,74`，`next=1548,877..1592,921`，`episodes=1630,877..1674,921`。截圖：返回鍵在左上，右邊依序是下一集、選集、音軌與字幕、全螢幕，片名置中 |
| 按鈕行為 | `tap=` 點每個按鈕 | `seek via=fwd10`、`seek via=back10`、`pause via=button`、`play via=button`、靜音與取消（`via=button`）、`menu panel open`／`closed via=button`、`fullscreen=true via=button`、`fullscreen=false via=F` |
| log | 4 次執行 | 結束碼都是 0。`panic` 0 行 |
| regress | `tools/regress.sh --bin <新> --base <前次>` | `summary pass=16 diff=0`。`load_max` 是 24.10 |
| 執行檔大小 | `ls -l` | 前次 30989936 bytes，改後 30976672 bytes，少 13264 bytes |

## 其他

- design-4 的 scratchpad 有 `target/`（約 1.6 GB），platform 已刪除。
