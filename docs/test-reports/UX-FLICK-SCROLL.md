# 測試報告：UX-FLICK-SCROLL

- **Issue／PR：** issue #347，PR #352（head `53334bbb`）
- **Review：** PASS（issue #347 lead 留言）
- **合併 commit：** `000e8f4e`（`tools/issue.py merge 352`）
- **版號線：** v0.6.0
- **日期：** 2026-12-18

## 改動檔案（合併 commit 相對 main）

```
 docs/design/UX-FLICK-SCROLL.md | 236 ++++++++++++++
 docs/usage.md                  |  27 +-
 src/browse.rs                  | 715 ++++++++++++++++++++++++++++++++++++++++-
 src/browse_details.rs          |  14 +-
 src/browse_scroll.rs           | 461 +++++++++++++++++++++++++-
 src/theme.rs                   |  25 ++
```

選片畫面可以用滑鼠或觸控按住拖曳，也可以用觸控板雙指撥動（REQ-UX-069）。放開時有速度就有慣性，排與集數清單停在整數欄或列。`NFVIEW_UI_SCRIPT` 新增 `press=`、`move=`、`release=`、`drag=`、`pan=`、`swipe=`、`fullscreen=`。

## 檢查程序

1. 合併前確認 PR head 是 `53334bbb`，分支的基底是新歷史（`c895a66` 是它的祖先）。`git merge-tree` 對 main 沒有衝突。PR 的 Actions（`linux`、`windows`）都通過。
2. 合併前確認 `git log origin/main..main` 的作者都是 `wusung`。
3. 合併經 `tools/lowload.sh --max 20 --hold 30` 等負載降下來，再執行 `tools/issue.py merge 352`。
4. 從 `../wt/platform-merge` 複製執行檔。它的 `src`、`tests`、`Cargo.*` 和合併 commit 相同。
5. 用新執行檔執行 PR 的腳本 9 次，每個腳本先用 `1:key=enter` 選設定檔。指令加主 tree 的 `tools/headless.sh`，設 `NFVIEW_UI_LAYOUT=1` 與 `OMNIPLAY_NO_AUDIO=1`，用暫時的 `HOME` 與 4 個 XDG 變數，假資料是 `tests/fixtures/browse`。視窗是預設的 1280x720。
6. 用 Python 讀 `[ui] scroll` 行，確認 `pos` 只增不減，並數行數。
7. 用 `tools/regress.sh` 比較新執行檔與前次結果（TD-NF-HOME-PINOT 合併後）。

只用假資料。platform 沒有送服務的請求。

## 結果

REQ-UX-069 的項目（第 5 步）：

| 項目 | 腳本 | 結果 |
|---|---|---|
| (1) 拖曳後停住再放開 | `3:drag=640,640,0,-300,300,200` | `fling v=0`，`drag end page pos=300.0`，之後沒有 `scroll` 行 |
| (2) 快速拖曳 | `3:drag=640,640,0,-300,100,0` | `fling v=2400`，`scroll page` 91 行，300.0 到 1500.0 只增不減，最後 `ms=1502` |
| (3) 排的慣性與對齊 | `3:drag=900,550,-200,0,200,0` | `fling v=800`，`scroll row=0` 103 行只增不減，停在 706.2（3 × 235.4），`ms=1701`。`scroll page` 0 行 |
| (4) 4 px 是點擊 | `3:drag=160,550,4,0,40,0` | `page=details open id=81034` |
| (4) 10 px 是拖曳 | `3:drag=160,550,10,0,40,0` | `drag row=0`，沒有 `page=details` |
| (5) 滑動中按下 | (2) 加 `3.5:press=160,550;3.55:release=160,550` | t=3.538 印 `fling stop`，之後 `scroll` 0 行，沒有 `page=details` |
| (7) 斜向拖曳只捲排 | `3:drag=900,550,-100,20,100,0` | `scroll row=0` 104 行只增不減，停在 706.2。`scroll page` 0 行 |
| (8) 觸控板 `End` | `3:hover=640,640;3.1:swipe=0,-30,10,10` | `fling v=2400 src=ended`，`scroll page` 92 行只增不減，停在 1500.0，`ms=1516` |
| (8) 100 ms 備援 | 同上加 `,noend` | `fling v=2700 src=timeout t=3.329 last=3.229`，最後 1 次移動後 100 ms。`scroll page` 92 行只增不減，停在 1650.0 |

(6) 頁底、(8) 排與沒有 `Start` 的情況、(9) 全螢幕、(10) 播放畫面、詳細頁的集數清單：platform 沒有重跑，結果見 PR #352 的內文。(11) 觸控螢幕是 qa 的項目。

| 驗收條件 | 結果 |
|---|---|
| 1. 設計文件 | `docs/design/UX-FLICK-SCROLL.md` 已合併（236 行） |
| 2. REQ-UX-069 | 見上表。9 次執行的結束碼都是 124（platform 設的 `timeout`），`panic` 0 行 |
| 3. 單元測試 | 新的測試都通過（見條件 5） |
| 4. 閒置 CPU | 引用 PR 的量測：改前改後都是 `cpu_avg=0.0% cpu_max=0.0%` |
| 5. build、test、clippy | 都通過。lib 853 passed，4 ignored，0 failed（前次 838）。`omniplay` 執行檔 24 passed。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-352.log` |
| 5. regress | `summary pass=16 diff=0`。`load_max` 是 19.17 |
| 5. PR 的 Actions | `linux` pass（3m26s），`windows` pass（1m54s） |
| 合併與 push | `MERGED PR #352 (UX-FLICK-SCROLL) as 000e8f4e; pushed main`。作者都是 `wusung` |
| 執行檔大小 | 前次 31228040 bytes，改後 31257136 bytes |

(2) 的放開速度是 2400，PR 寫 2100。速度是放開前 100 ms 的平均，會隨畫面處理的時間點變動。總距離仍大於 300 px，時間在 1.5 s 左右。

## 其他

- PR 寫改後的 PSS 較高（167 MiB，改前 128 MiB）。原因可能是捲動後載入的卡片圖較多，沒有分開量。
- design-8 的 worktree 已刪除（分支保留）。它的 scratchpad 有 `target/` 與 `target-base/`（合計約 2.8 GB），platform 已刪除。
