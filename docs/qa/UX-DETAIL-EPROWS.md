# qa 報告：UX-DETAIL-EPROWS

- **Issue：** #413（PR #416）
- **合併 commit：** `65a1324f`（0.7.0）。執行檔用 `git archive` 取出後 build，31627216 bytes，和 platform 的報告相同。
- **日期：** 2026-12-21
- **方式：** issue #413 的驗收 1～3（REQ-STY-007、REQ-UX-083、720 高度）。`browse --fake` 6 次。
- **執行環境：** 每次用新的暫時 `HOME` 與 4 個 `XDG_*`。開視窗的指令加主 tree 的 `tools/headless.sh`。設 `OMNIPLAY_NO_AUDIO=1` 與 `NFVIEW_UI_LAYOUT=1`。假資料取自 `65a1324f` 的 `tests/fixtures/browse`。只用假資料，沒有送服務的請求。
- **開詳細頁：** 選設定檔，搜尋完整片名，按 `Enter`（`2:key=enter;4:key=slash;5:text=<片名>;7:key=enter;8:key=enter`）。
- **截圖：** 12 張，只在 qa scratchpad，判讀後刪除。
- **6 次的結束碼都是 0。** `panic` 與 `unknown action` 都是 0 行。

| 次 | 片 | 視窗 | 操作 |
|---|---|---|---|
| w | 89601（影集，1 季 3 集，第 2 集有 bookmark） | 1280x720 | 截圖。滑鼠移到第 1 列（700,560），截圖。移到 (1270,100)，截圖。`Tab` 2 次，截圖 |
| n | 89601 | 1248x591 | 截圖 |
| x | 89601 | 1888x951 | 截圖 |
| m | 89602（電影，有預告） | 1280x720 | 截圖。`Tab` 2 次，截圖 |
| s | 81001（3 季） | 1280x720 | 截圖。`↓`，`→`，截圖，`Enter` |
| e | 81001 | 1280x720 | 開詳細頁後按 `Esc` |

## 結果：PASS

## 驗收 1：REQ-STY-007 (1)～(5)

`[ui] layout details` 行（w、n、x 相同的部分）：

```
heading=24:...,482,48,28 season_font=18 eps band=<wide|narrow> h=136 gap=0 pad=16 r=4 line=64,64,64 current_bg=51,51,51 num=24:210,210,210 title=16 len=16 syn=14/20:210,210,210
```

| 條件 | log 或截圖 | 結果 |
|---|---|---|
| (1) 標題與季名的字級 | `heading=24`，`season_font=18` | PASS |
| (2) 列高、間距、底色、分隔線 | `h=136 gap=0`。x 的 3 列 y 是 530、666、802（差 136）。`current_bg=51,51,51`，只有第 2 列是 `cur`。`line=64,64,64`。截圖：只有第 2 列有底色，每列下邊有線，第 1 列上邊也有線 | PASS |
| (2b) 滑鼠停在列上 | w：`rows=0:...:hover`，`[ui] cursor pointer`。截圖：第 1 列的縮圖中央有圓形播放圖示，列沒有底色，文字顏色不變。移開後 `cursor default`，截圖沒有圖示 | PASS |
| (3) 縮圖 | 寬版（w 1280、x 1888）`still=142x80:r4`，窄版（n 1248）`still=130x73:r4` | PASS |
| (4) bookmark 的進度條 | 第 2 列 `cur:bar`。81001 的行有 `bar=4:128,128,128:255,255,255`。截圖：第 2 集縮圖底邊有白色的已看部分與灰色的底 | PASS |
| (5) 集數、集名、片長、簡介 | `num=24:210,210,210`，`title=16`，`len=16`，`syn=14/20:210,210,210` | PASS |

## 驗收 2：REQ-UX-083 (1)～(4)

| 條件 | 指令或截圖 | 結果 |
|---|---|---|
| (1) 圖片區沒有按鍵提示 | 電影（m）、1 季影集（w、n、x）、3 季影集（s）的截圖 | PASS。都沒有按鍵提示的文字。右上角的「關閉 Esc」按鈕照舊 |
| (2) `rg -n '播放選取的集' src/` | 在 `65a1324f` 的原始碼執行 | 沒有結果，rc=1 |
| (3) 只用按鍵 | s：`↓` 後 `focus page=details episode=1`。`→` 後 `season index=1 number=2`。`Enter` 後 `loading show kind=play`，`play request id=95001100`。e：`Esc` 後 `page=search back`，詳細頁關閉 | PASS |
| (4) 按鍵表 | `docs/usage.md` 4.13 節「按鍵」表 | `Enter`、`↑`、`↓`、`←`、`→`、`Esc` 各 1 列，另有 `Tab` |

## 驗收 3：720 高度

| 片 | log | 截圖 | 結果 |
|---|---|---|---|
| 89601（影集） | 開啟時 `page off=0 max=474 view=628`。`Tab` 2 次後 `details reveal top=4`，`off=474`，預告 `item=172,523,242,165`（下緣 688，視窗 720） | 「預告及更多資訊」與預告項目完整顯示，項目有焦點框 | PASS |
| 89602（電影） | `page off=0 max=0 content=582 view=628`，預告 `item=172,477,242,165`，`Tab` 2 次後 `focus=trailer` | 不用捲動，預告項目完整顯示 | PASS |

- 其他尺寸：n（1248x591）`max=603 view=499`，x（1888x951）`max=243 view=859`。

## 其他

- 驗收 4、5（單元測試、build、test、clippy、regress、PR check）由 platform 驗證，見 `docs/test-reports/UX-DETAIL-EPROWS.md`（passed 991，failed 0）。
- 觀察，不在本任務的驗收：
  - 3 季影集換到第 2 季後，播放鍵的文字仍是「播放 第 1 季第 1 集」。`Enter` 播的是第 2 季第 1 集（焦點所在的集，和按鍵表相同）。
  - 從這次播放返回時，log 是 `page=details back from play id=81001 season=1 episode=0`，回到第 1 季。
  - 整頁捲到底時，右上角的「關閉 Esc」按鈕固定不動，集的列從它下面捲過。文字沒有重疊。
