# 測試報告：UX-CONTEXT-MENU-BROWSE

- **Issue／PR：** issue #367，PR #370（head `73ded90a`，合併 main 後重審）
- **Review：** PASS（issue #367 lead 留言）
- **合併 commit：** `7fd93264`（`tools/issue.py merge 370`）
- **版號線：** v0.7.0（`docs/releases/next.md` 的 0.7.0 目標任務）
- **日期：** 2026-12-21

## 改動檔案（合併 commit 相對 main）

```
 docs/design/UX-CONTEXT-MENU-BROWSE.md | 188 ++++++++++++
 docs/usage.md                         |  30 ++
 src/browse.rs                         | 258 +++++++++++++++--
 src/browse_details.rs                 |  22 +-
 src/context_menu.rs                   | 520 ++++++++++++++++++++++++++++++++++
 src/lib.rs                            |   1 +
 src/theme.rs                          |  45 +++
```

- 卡片與詳細頁的集有右鍵選單（REQ-UX-073～075）。
- 卡片的項目：播放、詳細資料、加入或移除我的清單。服務不支援清單寫入時，沒有清單的項目。
- 集的項目：播放這一集。
- 共用的選單元件在 `src/context_menu.rs`。UX-CONTEXT-MENU-PLAYER 也用它。
- `NFVIEW_UI_SCRIPT` 新增 `rtap=`、`key=shift+f10`、`window-focus=on|off`。

## 檢查程序

1. 合併前確認 PR head 是 `73ded90a`，分支的基底是新歷史（`c895a66` 是它的祖先）。`git merge-tree` 對 main 沒有衝突。
2. 確認任務在 `docs/releases/next.md` 的 0.7.0 目標任務。
3. 確認 PR 的 Actions（`linux`、`windows`）都通過。
4. 合併前確認 `git log origin/main..main` 的作者都是 `wusung`。
5. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 370`。
6. 從 `../wt/platform-merge` 複製執行檔。它的 `src`、`tests`、`Cargo.*` 和合併 commit 相同。
7. 用新執行檔執行 `browse --fake tests/fixtures/browse` 11 次。
   - 指令加主 tree 的 `tools/headless.sh`，設 `NFVIEW_UI_LAYOUT=1` 與 `OMNIPLAY_NO_AUDIO=1`。
   - 用暫時的 `HOME` 與 4 個 XDG 變數。
   - 首頁第 1 排第 1 張卡片在 (150,550)，第 2 張在 (400,550)。
8. 用 `tools/regress.sh` 比較新執行檔與前次結果（DEF-PLAY-SIGTERM-HIDDEN 合併後）。

只用假資料。platform 沒有送服務的請求。

## 結果

第 7 步：

| 項目 | 腳本（摘要） | log（摘要） |
|---|---|---|
| 右鍵開選單 | `rtap=150,550` | `context open at=card items=play,details,mylist`，`menu=150,550,188,116` |
| 右下角放不下 | `rtap=1230,712`（1280×720） | `menu=1042,596,188,116`，往左、往上開，在視窗內 |
| 窄視窗 | `size=960,600`，`rtap=925,595` | `menu=737,479,188,116 window=960,600`，在視窗內 |
| 鍵盤開選單 | `key=escape`，`key=shift+f10`，`key=down`，`key=enter` | `close reason=esc`。`via=key`，`menu=48,486`（焦點卡片的左上角）。`pick=details`，`page=details open id=81034` |
| 按選單外 | `tap=600,630` | `close reason=outside` |
| 在另 1 張卡片按右鍵 | `rtap=150,550`，`rtap=400,550` | `close reason=reopen`，再 `context open`，選單在 400,550 |
| 視窗失去焦點 | `window-focus=off` | `close reason=focus` |
| 不開選單的位置 | 排名稱 `rtap=60,460`，頂端列 `rtap=700,40` | 沒有 `context open` |
| 選「播放」 | `key=down`，`key=enter` | `pick=play`，`card play id=81034`，`play request id=95034003 title=81034 direct=true`。`Esc` 後 `license released` |
| 選「加入我的清單」 | `key=down` 3 次，`key=enter`，2 輪 | 第 1 輪 `list send add=true`，`in_list=true`。第 2 輪選單第 3 項是「從我的清單移除」（截圖），`add=false`，`in_list=false` |
| Disney+ 的搜尋結果 | 搜尋「海風少年」，`rtap=150,450` | `items=play,details`，沒有清單的項目 |
| 集的右鍵 | 開 81034 的詳細頁，`rtap=600,480`，`key=down`，`key=enter` | `context open at=episode items=play`，`menu=600,480,188,44`。`focus page=details episode=2`，`play request id=95034002` |
| 對照：直接點同一集 | `tap=600,480` | `focus page=details episode=2`，`play request id=95034002`，和選單相同 |

- `[ui] context` 行都沒有片名與 id。
- 所有 `items=` 都沒有「從繼續觀看移除」。
- 截圖：選單是深灰底、白字，3 個項目。右下角的選單在卡片左上方，沒有超出視窗。

| 驗收條件 | 指令或步驟 | 結果 |
|---|---|---|
| REQ-UX-073 共通規則 | 第 7 步 | 開啟、鍵盤開啟、`esc`／`outside`／`reopen`／`focus`／`pick` 都有，log 格式相同 |
| REQ-UX-074 (1)～(6) | 第 7 步 | 首頁與搜尋結果都有。播放、詳細資料、清單 2 個方向都和現有的動作相同。Disney+ 沒有清單的項目 |
| REQ-UX-075 (1)(2)(4) | 第 7 步 | 集的選單播放的集和直接點相同 |
| REQ-UX-075 (3) | — | 未驗證。DEF-EP-UNRELEASED 還沒合併（PR 已寫明） |
| 2. 窄版與寬版截圖 | 第 7 步 | 2 種都在視窗內 |
| 3. build、test、clippy | `tools/issue.py merge 370`（platform-merge） | 都通過。passed 962，failed 0，ignored 4（前次 954）。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-370.log` |
| 3. PR 的 Actions | `gh pr checks 370` | `linux` pass（2m53s），`windows` pass（2m1s） |
| 3. regress | 第 8 步 | `summary pass=16 diff=0`，`load_max` 是 18.74，`lowload=1` |
| 合併與 push | 同條件 3 | `MERGED PR #370 (UX-CONTEXT-MENU-BROWSE) as 7fd93264; pushed main`。作者都是 `wusung` |
| 執行檔大小 | `stat` | 前次 31454032 bytes，改後 31482600 bytes |

## 其他

- 滑鼠開的選單沒有預設的焦點項目。開啟後直接按 `Enter` 不會選，要先按 `↓`。
- `play` 的 log 有 `direct=true` 與 `loading show kind=play`。這 2 項來自合併 main 後的 UX-LOADING 與直接播放。
- design-187 的 worktree 已刪除（分支保留）。
- PR #374（UX-CONTEXT-MENU-PLAYER）可以合併 main 解衝突，已通知 lead。
