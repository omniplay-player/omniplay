# qa 報告：UX-CONTEXT-MENU-BROWSE

- **Issue：** #367（PR #370）
- **合併 commit：** `7fd93264`（0.7.0）。執行檔：用 `git archive` 取出後 build，31482600 bytes，和 platform 的報告相同。
- **日期：** 2026-12-21
- **方式：** issue #367 的驗收 1、2（REQ-UX-073、074、075）。`browse --fake` 13 次。
- **執行環境：** 每次用新的暫時 `HOME` 與 5 個 `XDG_*`。開視窗的指令加主 tree 的 `tools/headless.sh`，視窗 1280x720（m3 是 960x600）。設 `OMNIPLAY_NO_AUDIO=1` 與 `NFVIEW_UI_LAYOUT=1`。假資料取自 `7fd93264` 的 `tests/fixtures/browse`。只用假資料與公開測試內容，沒有送服務的請求。
- **截圖：** 只在 qa scratchpad，判讀後刪除。

## 結果：PASS（REQ-UX-075 (3) 未驗證）

| 次 | 操作 | log（摘要） | 結果 |
|---|---|---|---|
| m1 | 第 1 張卡片 `rtap=150,550`，`Esc` | `context open at=card items=play,details,mylist`，`layout context menu=150,550,188,116 ... via=mouse`，`context close reason=esc` | PASS。截圖：深灰底、白字，「播放」「詳細資料」「加入我的清單」 |
| m1 | 再開，接著在第 2 張 `rtap=400,550` | `close reason=reopen`，再 `context open`，`menu=400,550,188,116` | PASS |
| m1 | 按選單外 `tap=600,630` | `close reason=outside` | PASS |
| m1 | 再開，`window-focus=off` | `close reason=focus` | PASS |
| m2 | 右下角 `rtap=1230,712` | `menu=1042,596,188,116 anchor=1230,712 window=1280,720` | PASS。往左、往上開。截圖：選單完整在視窗內 |
| m3 | 窄視窗 `size=960,600`，`rtap=925,595` | `menu=737,479,188,116 anchor=925,595 window=960,600` | PASS。截圖：選單完整在視窗內 |
| k1 | `Shift`+`F10`，`↓`，`Enter` | `menu=48,486,188,116 ... via=key`，`context pick=details`，`close reason=pick`，`page=details open id=81034 kind=show` | PASS。選單在焦點卡片的左上角 |
| k1 | 選單鍵（`key=menu`），`Esc` | `context open ... via=key`，`close reason=esc` | PASS |
| n1 | 排名稱 `rtap=60,460`，頂端列 `rtap=700,40` | `context` 行 0 行 | PASS。這 2 個位置不開選單 |
| p1（第 2～4 次） | `rtap=150,550`，`↓`，`Enter` | `context pick=play`，`card play id=81034`，`play request id=95034003 title=81034 direct=true`。`Esc`：`license released` | PASS。3 次都相同 |
| l1 | `↓` 3 次，`Enter`，2 輪 | 第 1 輪 `pick=mylist`，`list send id=81034 add=true via=card`，`in_list=true`。第 2 輪 `add=false`，`in_list=false` | PASS。第 2 輪的截圖第 3 項是「從我的清單移除」 |
| d1 | 搜尋「海風少年」，Disney+ 的結果 `rtap=150,450` | `context open at=card items=play,details`，`menu=150,450,188,80` | PASS。沒有清單的項目，選單只有 2 項 |
| e1 | 81034 的詳細頁，集 `rtap=600,480`，`↓`，`Enter` | `context open at=episode items=play`，`menu=600,480,188,44`，`pick=play`，`focus page=details episode=2`，`play request id=95034002` | PASS。`Esc`：`license released` |
| e2 | 對照：直接點同一集 `tap=600,480` | `focus page=details episode=2`，`play request id=95034002` | 和 e1 相同 |

| 驗收條件 | 判定 | 證據 |
|---|---|---|
| REQ-UX-073 共通規則與 log 格式 | PASS | `open`（滑鼠與鍵盤）、`pick`、`close reason=esc／outside／reopen／focus／pick` 都有。`[ui] context` 行沒有片名與 id |
| REQ-UX-074 (1)～(6) 卡片的選單 | PASS | 首頁與搜尋結果。播放、詳細資料、清單 2 個方向都和現有的動作相同。Disney+ 沒有清單的項目。排名稱與頂端列不開 |
| REQ-UX-075 (1)(2)(4) 集的選單 | PASS | 只有「播放」。播的集和直接點相同（`id=95034002`） |
| REQ-UX-075 (3) | 未驗證 | 要 DEF-EP-UNRELEASED，還沒合併（platform 也記了） |
| 2. 窄版與寬版截圖 | PASS | m2、m3 的選單都在視窗內，右下放不下時往左、往上開 |
| 3. test、clippy、regress、Actions | PASS | 引用 platform 的報告（passed 962，`summary pass=16 diff=0`） |
| log | PASS | 13 次結束碼都是 0，`panic` 0 行，`unknown action` 0 行 |

## 其他

- **觀察（給 lead，不影響判定）：** p1 第 1 次，選單打開後馬上 `context close reason=focus`。腳本沒有送 `window-focus=off`。之後的 `↓` 移到第 2 排（`focus row=1 col=0`），`Enter` 開了別的片的詳細頁（`page=details open id=81014`）。同樣的腳本再跑 3 次都正常。原因 **[不確定]**：可能是 headless 顯示送了 1 次視窗失去焦點。
- 滑鼠開的選單沒有預設的焦點項目，要先按 `↓` 再按 `Enter`（platform 也記了）。
- 選單開著時，滑鼠下的卡片不展開（l1 的截圖）。

## 原始資料

- qa scratchpad 的 `cm/run.sh` 與各次的 log（本機，沒有 commit）。
