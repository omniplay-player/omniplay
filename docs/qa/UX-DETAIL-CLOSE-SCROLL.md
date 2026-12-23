# qa 報告：UX-DETAIL-CLOSE-SCROLL

- **Issue：** #451（PR #453）。0.9.0。
- **合併 commit：** `b6f92bf1`。執行檔用 `git archive` 取出後 build，32008920 bytes，和 platform 的報告相同。比較用的舊版是 `a25d367d`（同樣方式 build）。
- **日期：** 2026-12-22
- **方式：** REQ-STY-011 第 (5) 項與驗收 (5b)，issue #451 的驗收條件。`browse --fake` 5 次：新版 3 次、舊版 2 次。
- **執行環境：** 每次用新的暫時 `HOME` 與 4 個 `XDG_*`。開視窗的指令加主 tree 的 `tools/headless.sh`。設 `OMNIPLAY_NO_AUDIO=1` 與 `NFVIEW_UI_LAYOUT=1`。假資料取自 `b6f92bf1` 的 `tests/fixtures/browse`。只用假資料，沒有送服務的請求。
- **開詳細頁：** 選設定檔，搜尋「選集測試電影」（89801），按 `Enter` 2 次。
- **截圖：** 只在 qa scratchpad，判讀後刪除。
- **5 次的結束碼都是 0。** `panic`、`unknown action` 與 `script: bad` 都是 0 行。

| 次 | 版本 | 視窗 | 操作 |
|---|---|---|---|
| w-new | 新 | 1280x720 | 截圖。滑鼠停在關閉鍵（1065,148），截圖。滾輪往下 1 格，截圖。再往下 15 格，截圖。點關閉鍵的舊位置（1065,148），滑鼠停在那裡，截圖。`Esc` |
| w-old | 舊 | 1280x720 | 和 w-new 相同 |
| n-new | 新 | 1248x720 | 截圖。往下 15 格，截圖。往上 15 格，截圖。點關閉鍵（1015,148） |
| k-new | 新 | 1280x720 | `Tab` 7 次，`Esc` |
| k-old | 舊 | 1280x720 | 和 k-new 相同 |

## 結果：PASS

每次截圖時的 layout 行（w-new、w-old）：

| 時間 | 狀態 | `hero=` | 新版 `close=` | 舊版 `close=` |
|---|---|---|---|---|
| 10.0 | 捲動 0 | `182,112,917,517` | `1047,128,36,40:36` | `1047,128,36,40:36` |
| 14.5 | 往下 1 格 | `182,-24,917,517` | `1047,-8,36,40:36` | `1047,128,36,40:36` |
| 17.5 | 往下 16 格 | `182,-1401,917,517` | `1047,-1385,36,40:36` | `1047,128,36,40:36` |

| 驗收條件 | log 或截圖 | 結果 |
|---|---|---|
| 捲動 0 的位置不變 | w-new、w-old 都是 `close=1047,128,36,40:36`。`panel=182,112,917,608`，距面板上邊與右邊各 16，外層 36x40。n-new 是 `close=997,128,36,40:36`（`panel=199,112,850,608`） | PASS |
| 跟著內容捲動 | w-new 的 174 行 layout，`close` 的 y 減 `hero` 的 y 都是 16，x 都是 1047。n-new 的 294 行都是 16，x 都是 997。舊版的 `close` 一直是 `1047,128` | PASS |
| 和圖片區一起移出 | 往下 1 格後 `close` 的 y 是 -8，下緣在 32，面板上緣是 112，全部移出。截圖 w-new-c：右上沒有關閉鍵，片名與按鈕照常 | PASS |
| 卡片的標記沒有被蓋住 | 截圖 w-new-d：類似影片 3 張卡片右上的「1 小時 27 分鐘」「2 季」「共 12 集」都完整。舊版 w-old-d：X 圖示在面板右上，疊在內容上面 | PASS |
| 移出後點舊位置不關閉 | w-new：`tap=1065,148` 後沒有 `page=search back`，`Esc` 後才是 `t=21.000 page=search back`。舊版 w-old：`t=18.045 page=search back`（點了就關閉） | PASS |
| 移出後 `Esc` 關閉 | w-new：捲到 `close=1047,-1385` 時按 `Esc`，`page=search back` | PASS |
| 捲回頂端 | n-new：往上 15 格後 `close=997,128,36,40:36`，和捲動 0 相同。截圖 n-new-c：關閉鍵回到圖片區右上。點 `1015,148` 後 `page=search back` | PASS |
| 滑鼠停留的「關閉」與手形游標 | w-new：停在關閉鍵時 `[ui] cursor pointer`。截圖 w-new-b：關閉鍵底色變亮，下方顯示「關閉」 | PASS |
| 移出後舊位置沒有手形游標與提示 | w-new：第 18 秒點了以後是 `cursor default`，第 19 秒停在舊位置沒有再變成 `pointer`。截圖 w-new-e：沒有「關閉」提示 | PASS |
| 焦點順序不變 | k-new 與 k-old 的焦點順序相同：`mylist`、`more`、`collection index=0`、`similar index=0`、`play`、`mylist`、`more`，`Esc` 後 `page=search back` | PASS |
| 單元測試 | 引用 `docs/test-reports/.merge-PR-453.log`：`close_scrolls_with_content`、`close_click_scrolled` 都是 ok。合計 `1091 passed; 0 failed; 4 ignored`，另一組 `29 passed` | PASS |
| build、clippy、regress | 引用 platform 的報告：clippy `-D warnings` 通過，regress `summary pass=16 diff=0` | PASS |

## 其他

- 螢幕閱讀器的名稱「關閉」沒有實測，只由現有的單元測試檢查。
- 網頁版的依據：`docs/qa/NF-OBS-1222.md` 第 7 項（關閉鍵 `position: static`，跟著內容捲走）。

## v0.9.0-rc.1 重測

- **版本：** v0.9.0-rc.1（`bda335d7`）
- **執行檔：** `~/.local/bin/omniplay-rc`（32505408 bytes，sha256 開頭 `ee6812bc70649a02`，`--version` 印 `omniplay 0.1.0 (bda335d7)`）
- **日期：** 2026-12-23 08:47
- **方式：** `handoff/RC-v0.9.0-pm.md` 第 2 節。重跑主要驗收（REQ-STY-011 (5)、(5b)）的 w、n 2 次，腳本和上方相同。其他驗收引用 main 的結果。
- **執行環境：** 和上方相同。假資料用 `b6f92bf1` 的 `tests/fixtures/browse`，到 `bda335d7` 沒有改動。
- **判定：** PASS。
- 2 次的結束碼都是 0。`panic`、`unknown action`、`script: bad` 都是 0 行。

| 次 | rc.1 | main `b6f92bf1` |
|---|---|---|
| w（1280） | `close=1047,128`。往下捲 1 格後 `-8`，再捲 15 格後 `-1385`。在舊位置點一下，沒有關閉。`Esc` 在 t=21.001 關閉 | 相同（`Esc` 在 t=21.000） |
| n（1248） | 捲到底再捲回頂端後是 `997,128`。點一下在 t=18.027 關閉 | 相同（t=18.038） |
| `close.y − hero.y` | w、n 都是 16 | 相同 |

- `[browse]` 與 `[fake]` 的事件行除了暫存目錄，和 main 相同。另有 1 行非同步的 `profile service=disney none` 先後次序不同。
- 截圖判讀後已刪除：
  - 滑鼠移到關閉鍵時，出現「關閉」的提示。
  - 往下捲 1 格後，關閉鍵隨內容離開畫面。
