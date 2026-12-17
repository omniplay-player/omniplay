# 測試報告：UX-STYLE-PROFILE

- **Issue／PR：** issue #332，PR #335（head `4a6d3c9`）
- **Review：** 第 2 次 PASS（issue #332 lead 留言）
- **合併 commit：** `aa8dffa7`（`tools/issue.py merge 335`）
- **版號線：** v0.6.0
- **日期：** 2026-12-17

## 改動檔案（合併 commit 相對 main）

```
 docs/design/UX-STYLE-PROFILE.md | 125 ++++++++++++++++++++
 docs/usage.md                   |   1 +
 src/browse_profile.rs           | 252 +++++++++++++++++++++++++++++++++-------
 src/theme.rs                    | 103 +++++++++++-----
```

設定檔畫面照 REQ-STY-009 改樣式：黑色背景、標題、按鈕、頭像、名稱、滑鼠停留與焦點的狀態、「關閉」按鈕。按鈕群組左右置中。

## 檢查程序

1. 合併前確認 PR head 是 `4a6d3c9`，分支的基底是新歷史（`c895a66` 是它的祖先）。`git merge-tree` 對 main 與 PR #336 的分支都沒有衝突。PR 的 Actions（`linux`、`windows`）都通過。
2. 合併前確認 `git log origin/main..main` 的作者都是 `wusung`。
3. 合併經 `tools/lowload.sh --max 99 --hold 1` 取得 `nfperf.lock` 後執行，再執行 `tools/issue.py merge 335`。
4. 從 `../wt/platform-merge` 複製執行檔。它的 `src`、`tests`、`Cargo.*` 和合併 commit 相同。
5. 照 PR 的做法準備 3 個設定檔的假資料：複製 `tests/fixtures/browse` 到暫時目錄，執行 `jq '.profiles |= .[0:3]' profiles.json`。
6. 用新執行檔執行 `browse --fake`。指令都加主 tree 的 `tools/headless.sh`，設 `NFVIEW_UI_LAYOUT=1` 與 `OMNIPLAY_NO_AUDIO=1`，用暫時的 `HOME` 與 4 個 XDG 變數：
   - hover（913x901，3 個設定檔）：`3:shot=normal.png;4:hover=456,480;5:shot=hover2.png`
   - keys（913x901，3 個設定檔）：`3:shot=focus1.png;4:key=right;5:shot=focus2.png;6:key=enter;10:key=p;12:shot=switch-focus2.png;13:key=left;14:shot=switch-focus1.png;15:hover=456,598;16:shot=switch-hover-close.png`
   - wide（1888x951，3 個設定檔）：`3:shot=normal.png`
   - four（913x901，原本的 4 個設定檔）：`3:shot=normal.png`
7. 用 ImageMagick 數紅色系像素（R − max(G, B) > 40）。
8. 用 `tools/regress.sh` 比較新執行檔與前次結果（UX-STYLE-HOME 合併後）。

只用假資料。platform 沒有送服務的請求。

## 結果

layout 行的數值都和 PR #335 的量測相同：

| REQ-STY-009 | 實測（913x901，3 個設定檔） |
|---|---|
| (1) 背景 | `bg=rgba(0,0,0,1.00)`，截圖 (5,5) 是 (0,0,0) |
| (2) 標題 | `title=352.2,363,208.6,38 font=32 weight=700 color=rgba(255,255,255,1.00)` |
| (2) 按鈕 | `rect=304.5,417,96,125`、`408.5`、`512.5`，`radius=16 pad=12`，間距 408.5 − (304.5 + 96) = 8 |
| (2) 頭像 | `avatar=316.5,429,72,72 avatar_radius=12` |
| (2) 名稱 | `name=316.5,512,72,18 name_font=14`，一般狀態 `name_color=rgba(255,255,255,0.70)` |
| (3) 滑鼠停在第 2 個 | `btn=2 state=hover bg=rgba(255,255,255,0.10) name_color=rgba(255,255,255,1.00)` |
| (4) 左右空白 | `margin_l=304.5 margin_r=304.5` |
| 焦點 | `focus=1`、`focus=2`，`ring=rgba(255,255,255,1.00) ring_w=2 ring_radius=16` |
| 「關閉」 | `close=397,578,119.1,40 radius=20 pad=6,16 font=16 bg=rgba(0,0,0,0.70)`，滑鼠停留時 `bg=rgba(255,255,255,0.10) state=hover` |

| 驗收條件 | 結果 |
|---|---|
| 1. 設計文件 | `docs/design/UX-STYLE-PROFILE.md` 已合併（125 行） |
| 2. 913x901 的量測 | 見上表 |
| 2. 1888x951 置中 | `group=792,442,304,125 margin_l=792.0 margin_r=792.0` |
| 2. 4 個設定檔 | `cols=4 group=252.5,417,408,125 margin_l=252.5 margin_r=252.5` |
| 2. 紅色系像素 | 9 張截圖都是 0 |
| 3. 只用按鍵 | `key=right` 後 `focus #2`，`key=enter` 後 `switched #2`，`key=p` 開切換選單，`key=left` 後 `focus #1`。焦點框都是白色粗 2 |
| 4. 行為不變 | 現有的設定檔畫面測試都通過（見條件 5） |
| 5. build、test、clippy | 都通過。lib 814 passed，4 ignored，0 failed（前次 813）。`omniplay` 執行檔 24 passed。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-335.log` |
| 5. regress | `summary pass=16 diff=0`。`load_max` 是 34.23 |
| 5. PR 的 Actions | `linux` pass（3m22s），`windows` pass（1m46s） |
| log | 4 次執行，`panic` 0 行。結束碼 124 是 platform 設的 `timeout` |
| 合併與 push | `MERGED PR #335 (UX-STYLE-PROFILE) as aa8dffa7; pushed main`。作者都是 `wusung` |
| 執行檔大小 | 前次 31131648 bytes，改後 31155320 bytes，多 23672 bytes |

截圖在 platform 的 scratchpad：`hover/`、`keys/`、`wide/`、`four/` 4 個目錄。

## 其他

- `switch-hover-close.png` 的「關閉」按鈕，滑鼠停留的底色變化在截圖上不明顯。log 有 `state=hover bg=rgba(255,255,255,0.10)`。
- design-6 的 scratchpad 有 `target/`（約 1.6 GB）與執行檔，platform 已刪除。
