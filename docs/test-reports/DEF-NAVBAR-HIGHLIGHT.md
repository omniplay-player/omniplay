# 測試報告：DEF-NAVBAR-HIGHLIGHT

- **Issue／PR：** issue #340，PR #341（head `64c5e43`）
- **Review：** PASS（issue #340 lead 留言）
- **合併 commit：** `7143b3d8`（`tools/issue.py merge 341`）
- **版號線：** v0.6.0 的目標任務，也是 v0.5.0 的修正。合併後 pick 到 `release/v0.5.0`，出 rc.2
- **日期：** 2026-12-18

## 改動檔案（合併 commit 相對 main）

```
 src/browse.rs      |  2 +-
 src/browse_home.rs | 44 ++++++++++++++++++++++++++++++++++++++++++++
```

根因（swe 查明，見 PR #341）：

- 詳細頁的導覽列沒有反白。`BarView.page` 是 `Details`，`nav_active` 只認首頁與搜尋。
- qa 看到的是滑鼠停留的底色。開詳細頁後左邊多出「返回」，滑鼠沒有移動，停到前 1 格的項目上。

修正：`browse_home::bar_page()` 取堆疊中最上面不是詳細頁的頁面。詳細頁反白開它的那個頁面。從首頁開的詳細頁反白「首頁」。

## 檢查程序

1. 合併前確認 PR head 是 `64c5e43`，分支的基底是新歷史（`c895a66` 是它的祖先）。`git merge-tree` 對 main 沒有衝突。PR 的 Actions（`linux`、`windows`）都通過。
2. 合併前確認 `git log origin/main..main` 的作者都是 `wusung`。
3. 合併經 `tools/lowload.sh --max 99 --hold 1` 取得 `nfperf.lock` 後執行，再執行 `tools/issue.py merge 341`。
4. 從 `../wt/platform-merge` 複製執行檔。它的 `src`、`tests`、`Cargo.*` 和合併 commit 相同。
5. 用新執行檔執行 qa 的腳本 3 次。指令都加主 tree 的 `tools/headless.sh`，設 `NFVIEW_UI_LAYOUT=1` 與 `OMNIPLAY_NO_AUDIO=1`，用暫時的 `HOME` 與 4 個 XDG 變數，假資料是 `tests/fixtures/browse`：
   - 節目：`2:key=enter;4:tap=132,26;6.5:shot=a.png;7:key=down;7.5:key=enter;9.5:shot=b.png`
   - 按照語言瀏覽：同上，`tap=520,40`
   - 首頁：`2:key=enter;4:key=down;6.5:shot=a.png;7:key=enter;9.5:shot=b.png`
6. 用 `tools/regress.sh` 比較新執行檔與前次結果（UX-STYLE-PROFILE 合併後）。

只用假資料。platform 沒有送服務的請求。

## 結果

| 驗收條件 | 指令或步驟 | 結果 |
|---|---|---|
| 2. 從節目開詳細頁 | 第 5 步 | 節目頁 `shows@118,...:sel`，詳細頁 `shows@188,...:sel`（多了「返回」）。截圖的「節目」反白，「首頁」是較暗的滑鼠停留底色 |
| 2. 從按照語言瀏覽開 | 第 5 步 | 頁面 `languages@462,...:sel`，詳細頁 `languages@532,...:sel`。截圖的「按照語言瀏覽」反白 |
| 2. 從首頁開 | 第 5 步 | 首頁 `home@48,...:sel`，詳細頁 `home@118,...:sel` |
| 3. 單元測試 | `bar_details_highlight` | ok |
| 4. build、test、clippy | `tools/issue.py merge 341`（platform-merge） | 都通過。lib 815 passed，4 ignored，0 failed（前次 814）。`omniplay` 執行檔 24 passed。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-341.log` |
| 4. regress | `tools/regress.sh --bin <新> --base <前次>` | `summary pass=16 diff=0`。`load_max` 是 22.16 |
| 4. PR 的 Actions | `gh pr checks 341` | `linux` pass（3m41s），`windows` pass（1m30s） |
| log | 3 次執行 | `panic` 0 行。結束碼 124 是 platform 設的 `timeout` |
| 合併與 push | 同條件 4 | `MERGED PR #341 (DEF-NAVBAR-HIGHLIGHT) as 7143b3d8; pushed main`。作者都是 `wusung` |
| 執行檔大小 | `ls -l` | 前次 31155320 bytes，改後 31162488 bytes |

驗收條件 1（根因與 2 邊的重現）在 PR #341 的內文。

## release 線

`git merge-tree` 確認合併 commit 對 `release/v0.5.0` 沒有衝突。platform 用 `tools/release.py pick 0.5.0 7143b3d8` pick 到 release 線，再出 rc.2。
