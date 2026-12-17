# 測試報告：UX-STYLE-HOME

- **Issue／PR：** issue #331，PR #333（head `989d70e`）
- **Review：** PASS（issue #331 lead 留言）
- **合併 commit：** `a5c1aa80`（`tools/issue.py merge 333`）
- **版號線：** v0.6.0（v0.5.0 切線後合併）
- **日期：** 2026-12-17

## 改動檔案（合併 commit 相對 main）

```
 docs/design/UX-STYLE-HOME.md | 217 +++++++++++++++++++++
 docs/usage.md                |  37 +++-
 src/browse.rs                | 218 +++++++++++++++------
 src/browse_home.rs           | 448 ++++++++++++++++++++++++++++++-------------
 src/browse_nav.rs            |   2 +-
 src/theme.rs                 | 216 ++++++++++++++++-----
```

首頁照 REQ-STY-002～005、010 改樣式：頂端列、排與卡片、進度條、展開卡片、焦點框。數值依視窗寬度分 3 個區間。

## 檢查程序

1. 合併前確認 PR head 是 `989d70e`，分支的基底是新歷史（`c895a66` 是它的祖先）。`git merge-tree` 對 main 沒有衝突。PR 的 Actions（`linux`、`windows`）都通過。
2. 確認 `release/v0.5.0` 已建立，`docs/releases/next.md` 已改成 0.6.0（目標任務含 UX-STYLE-HOME）。
3. 合併前確認 `git log origin/main..main` 的作者都是 `wusung`。
4. 合併經 `tools/lowload.sh --max 99 --hold 1` 取得 `nfperf.lock` 後執行，再執行 `tools/issue.py merge 333`。
5. 從 `../wt/platform-merge` 複製執行檔。它的 `src`、`tests`、`Cargo.*` 和合併 commit 相同。
6. 用新執行檔執行 `browse --fake tests/fixtures/browse`。視窗大小是 1248x591、1440x810、1888x951，每種大小 3 個腳本。指令都加主 tree 的 `tools/headless.sh`，設 `NFVIEW_UI_LAYOUT=1` 與 `OMNIPLAY_NO_AUDIO=1`，用暫時的 `HOME` 與 4 個 XDG 變數：
   - A（首頁與捲動）：`2:key=enter;5:shot=home.png;6:wheel=-15;7.5:shot=scrolled.png`
   - F（只用按鍵的焦點）：`2:key=enter;4:shot=focustile.png;4.5:key=up;5:key=up;6:shot=focusbar.png;6.5:key=right;7.5:shot=focusbar2.png`
   - C（展開卡片）：`2:key=enter;4:hover=<第 2 張卡片>;6:shot=card.png;6.3:key=tab;7:shot=cardfocus.png`
7. 用 ImageMagick 數每張截圖的紅色像素（r ≥ 150、r − g ≥ 80、r − b ≥ 80）。
8. 用 `tools/regress.sh` 比較新執行檔與前次結果（UX-SKIP 合併後）。

只用假資料。platform 沒有送服務的請求。

## 結果

layout 行的數值都和 PR #333 的量測相同：

| 項目 | 1248x591 | 1440x810 | 1888x951 |
|---|---|---|---|
| 頂端列 | `rect=0,0,1248,80 pad=36 font=16 radius=24 gap=6` | `pad=48`，其他相同 | `pad=60`，其他相同 |
| 項目 | `home@36,18,64,44`、`search@1040`、`profile@1121,18,91,44` | `home@48`、`profile@1301,18,91,44` | `home@60`、`profile@1737,18,91,44` |
| 捲動後 | `bg=000000ff`，截圖 (5,5)、(5,75) 都是 (0,0,0) | 同左 | 同左 |
| 卡片 | `tile=284.2x159.9 cols=4 x0=36 step=292.2 band=1 radius=8` | `tile=259.4x145.9 cols=5 x0=48 band=2 radius=12` | `tile=285.5x160.6 cols=6 x0=60 band=3 radius=12` |
| 捲動後的排 | `rows=1@102,2@325,3@548`，`titles=1@36,71,21` | `rows=1@102,2@318,...`，`titles=1@48,64,28` | `rows=1@117,2@347,...`，`titles=1@60,79,28` |
| 進度條 | `92.8,633.9,170.5,3.0:8.5:0.050` | `99.9,626.9,155.6,3.0:7.8:0.050` | `117.1,641.6,171.3,3.0:8.6:0.050` |
| 展開卡片 | `card=257,192,426,399 play=273,450,34,34 mylist=315,448,38,38` | `card=251,425,389,385` | `card=282,446,428,407 play=298,705,34,34` |
| 展開卡片的樣式 | `radius=6 shadow=000000bf:0,3:10 btn_bg=2a2a2a99 text=bcbcbcff font=16` | 同左 | 同左 |
| 焦點：卡片 | `tile=36,...,284,160 ring=2:ffffffff radius=8` | `tile=48,...,259,146 ring=2 radius=12` | `tile=60,...,286,161 ring=2 radius=12` |
| 焦點：頂端列 | `focus=36,18,64,44` → 按右鍵後 `106,18,64,44`，`ring=2:ffffffff` | `48` → `118` | `60` → `130` |
| 焦點：展開卡片按鈕 | `focus=play:268,445,44,44` | `play:262,657,44,44` | `play:293,700,44,44` |

| 驗收條件 | 結果 |
|---|---|
| 1. 設計文件 | `docs/design/UX-STYLE-HOME.md` 已合併（217 行） |
| 2. 3 種大小的量測 | 見上表，和 PR 的數值相同 |
| 2. 紅色像素 | 21 張截圖（3 種大小 × 7 張）都是 0 |
| 3. 只用按鍵的焦點 | F 與 C 的焦點框都是 `ring=2:ffffffff`。截圖 `focusbar2.png` 的白框在「節目」上，`cardfocus.png` 的白色圓框在播放鍵上 |
| 4. 行為不變 | 現有的首頁、焦點、捲動、展開卡片、我的清單測試都通過（見條件 5） |
| 5. build、test、clippy | 都通過。lib 813 passed，4 ignored，0 failed（前次 811）。`omniplay` 執行檔 24 passed。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-333.log` |
| 5. regress | `summary pass=16 diff=0`。`load_max` 是 22.60 |
| 5. PR 的 Actions | `linux` pass（3m11s），`windows` pass（2m20s） |
| log | 9 次執行，`panic` 0 行 |
| 合併與 push | `MERGED PR #333 (UX-STYLE-HOME) as a5c1aa80; pushed main`。作者都是 `wusung` |
| 執行檔大小 | 前次 31118272 bytes，改後 31131648 bytes，多 13376 bytes |

截圖在 platform 的 scratchpad：`A<大小>/`、`F<大小>/`、`C<大小>/` 3 種目錄。

## 其他

- F 腳本第 1 行焦點的 y 是 345（1248）與 352（1440、1888），PR 是 479 與 486。這行在首頁版面還沒穩定前印出，截圖中焦點框在第 1 排的卡片上。x 與尺寸都和 PR 相同。
- design-5 的 scratchpad 有 `target/`（約 1.6 GB）與執行檔，platform 已刪除。
