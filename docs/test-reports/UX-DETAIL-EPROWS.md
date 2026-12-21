# 測試報告：UX-DETAIL-EPROWS

- **Issue／PR：** issue #413，PR #416（head `21423b60`）
- **Review：** PASS（PR #416 的 review，head `21423b60`）
- **合併 commit：** `65a1324f`（`tools/issue.py merge 416`）
- **版號線：** v0.7.0（`docs/releases/next.md` 的 0.7.0 目標任務）
- **日期：** 2026-12-21

## 改動檔案（合併 commit 相對 main）

```
 docs/design/UX-DETAIL-EPROWS.md             | 165 +++++++
 docs/usage.md                               |  35 +-
 src/browse.rs                               |  33 +-
 src/browse_details.rs                       | 690 ++++++++++++++++++++++------
 src/theme.rs                                | 114 ++++-
 tests/fixtures/browse/titles-ux-eprows.json |   4 +
```

- 集的列改成網頁版的樣式（REQ-STY-007）：列高 136，沒有間距，目前這一集有底色，縮圖底邊有進度條。
- 圖片區的按鍵提示刪除（REQ-UX-083）。按鍵說明寫在 `docs/usage.md` 4.13 節的「按鍵」表。
- 詳細頁改成整頁捲動。`Tab` 到預告項目時捲到看得到它。
- 新假資料有 2 部片：
  - 89601：影集，1 季 3 集。第 2 集有 bookmark。有預告。
  - 89602：電影，有預告。

## 檢查程序

1. 合併前確認 PR head 是 `21423b60`，最新 review 的 head 也是它。分支的基底是新歷史（`c895a66` 是它的祖先）。`git merge-tree` 對 main 沒有衝突。
2. 確認任務在 `docs/releases/next.md` 的 0.7.0 目標任務。
3. 確認 PR 的 Actions（`linux`、`windows`）都通過。
4. 合併前確認 `git log origin/main..main` 的作者都是 `wusung`。
5. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 416`。
6. 從 `../wt/platform-merge` 複製執行檔。它的 `src`、`tests`、`Cargo.*` 和合併 commit 相同。
7. 用新執行檔執行 `browse --fake tests/fixtures/browse` 4 次。
   - 指令加主 tree 的 `tools/headless.sh`，設 `NFVIEW_UI_LAYOUT=1` 與 `OMNIPLAY_NO_AUDIO=1`。
   - 用暫時的 `HOME` 與 4 個 XDG 變數。
   - 搜尋完整片名，開詳細頁：`2:key=enter;4:key=slash;5:text=<片名>;7:key=enter;8:key=enter`。
   - e1：89601，1280×720，再按 `Tab` 2 次。
   - e2：89601，`OMNIPLAY_WINDOW_SIZE=1888x951`。
   - e3：89601，`OMNIPLAY_WINDOW_SIZE=1248x591`。
   - e4：89602，1280×720。
8. 用 `tools/regress.sh` 比較新執行檔與前次結果（UX-DETAIL-FILL-NF 合併後）。

只用假資料。platform 沒有送服務的請求。

## 結果

第 7 步（`[ui] layout details` 行）：

| 測試 | `window inner` | 集的列 | 整頁捲動 |
|---|---|---|---|
| e1 | 1280x720 | `band=wide h=136 gap=0`，`still=142x80:r4`。第 2 列是 `cur:bar` | 開啟時 `off=0 max=474`。`Tab` 2 次後 `details reveal top=4`，`off=474`，預告 `item=172,523,242,165`（下緣 688） |
| e2 | 1888x951 | `band=wide`，3 列的 y 是 530、666、802（差 136）。只有第 2 列是 `cur:bar` | `off=0 max=243 view=859` |
| e3 | 1248x591 | `band=narrow`，`still=130x73:r4` | `off=0 max=603 view=499` |
| e4（電影） | 1280x720 | — | `off=0 max=0`，預告 `item=172,477,242,165`，不用捲動 |

- 3 種寬度的共同數值：
  - 字級：標題 24、季名 18。
  - 列：padding 16、圓角 4、框線 rgb(64,64,64)。目前這一集的底色是 rgb(51,51,51)。
  - 進度條：高 4。底色是 rgb(128,128,128)。
  - 進度條已看的部分：rgb(255,255,255)。
- 截圖：圖片區沒有按鍵提示。第 2 集的列有底色與縮圖的進度條。捲到底時「預告及更多資訊」完整顯示，項目有焦點框。

| 驗收條件 | 指令或步驟 | 結果 |
|---|---|---|
| 1. REQ-STY-007 (1)～(5) | 第 7 步 e1～e3，單元測試 `episode_rows`、`detail_episode_band` | 數值見上表。寬版與窄版的縮圖尺寸不同 |
| 2. REQ-UX-083 (1)(2) | 第 7 步截圖，`rg '播放選取的集\|Tab：換按鈕' src/`，單元測試 `no_key_hints` | 截圖沒有按鍵提示。`rg` 沒有結果（rc=1）。測試 ok |
| 2. REQ-UX-083 (3)(4) | 原本的按鍵測試，`docs/usage.md` | 按鍵測試都通過。4.13 節有「按鍵」表 |
| 3. 720 高度 | 第 7 步 e1、e4，單元測試 `trailer_in_view_720` | 影集的預告捲到後完整顯示。電影不用捲動 |
| 4. 單元測試 | `trailer_focus_no_menu` | ok |
| 5. build、test、clippy | `tools/issue.py merge 416`（platform-merge） | 都通過。passed 991，failed 0，ignored 4（前次 984）。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-416.log` |
| 5. PR 的 Actions | `gh pr checks 416` | `linux` pass（3m18s），`windows` pass（1m29s） |
| 5. regress | 第 8 步 | `summary pass=16 diff=0`，`load_max` 是 32.44，`lowload=1` |
| 合併與 push | 同條件 5 | `MERGED PR #416 (UX-DETAIL-EPROWS) as 65a1324f; pushed main`。作者都是 `wusung` |
| 執行檔大小 | `stat` | 前次 31622720 bytes，改後 31627216 bytes |

## 其他

- UX-TRAILER-BTN 報告有 1 個已知問題：720 高度時，影集的預告超出視窗下緣。本任務改成整頁捲動，解決了這個問題。
- 開啟詳細頁時頁面在頂端，不再把焦點的集捲進畫面（PR 已寫明）。
- UX-DETAIL-SIMILAR（#415）之後合併 main，接整頁捲動。
- design-210 的 worktree 已刪除（分支保留）。它的 scratchpad 沒有 build 產物。
