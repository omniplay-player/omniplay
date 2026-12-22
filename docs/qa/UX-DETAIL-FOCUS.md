# qa 報告：UX-DETAIL-FOCUS

- **Issue：** #433（PR #435）。
- **合併 commit：** `6210dc82`（0.8.0）。
- **執行檔：** main `53397454` 用 `git archive` 取出後 build，31974048 bytes，sha256 開頭 `c8edafe250887896`。`53397454` 包含 `6210dc82` 與 UX-DETAIL-KEYNAV（`96fc1f2a`）。之後的合併只改 DSN 與 Windows 的程式碼。platform 的執行檔是 31974032 bytes。差 16 bytes 的原因：archive 沒有 `.git`，`--version` 印 `(unknown)`。
- **日期：** 2026-12-22
- **方式：** REQ-STY-010 (3)。`browse --fake` 4 次：2 部假片，窄版 1248x720 與寬版 1280x720 各 1 次。只用按鍵移動焦點。
- **執行環境：** 每次用新的暫時 `HOME` 與 4 個 `XDG_*`，跑完刪除。開視窗的指令加主 tree 的 `tools/headless.sh`。設 `OMNIPLAY_NO_AUDIO=1` 與 `NFVIEW_UI_LAYOUT=1`。視窗大小用 `OMNIPLAY_WINDOW_SIZE`。假資料取自 `53397454` 的 `tests/fixtures/browse`（`titles-ux-keynav.json`）。只用假資料，沒有送服務的請求。
- **開詳細頁：** 選設定檔，搜尋完整片名，按 `Enter`（`2:key=enter;4:key=slash;5:text=<片名>;7:key=enter;8:key=enter`）。
- **按鍵：** 第 10 秒截圖。按 `↓`，截圖。之後按 `Tab` 8 次，每次截圖。
- **截圖：** 只在 qa scratchpad，判讀後刪除。
- **4 次的結束碼都是 0。** `panic`、`unknown action` 與 `script: bad` 都是 0 行。

| 次 | 片 | 視窗 |
|---|---|---|
| fsn | 89851「鍵盤測試影集」（2 季，4 位演員，2 個預告，類似影片） | 1248x720 |
| fsw | 89851 | 1280x720 |
| fmn | 89853「鍵盤測試電影」（預告，選集，類似影片） | 1248x720 |
| fmw | 89853 | 1280x720 |

## 結果：PASS

- 圓形關閉鍵沒有鍵盤焦點，本報告沒有驗證它的焦點框。原因：lead 決定 145 補充（issue #433，採 A）把驗收條件 1 改成「現在可以取得鍵盤焦點的 5 種元素」。REQ-UX-085 與 UX-DETAIL-KEYNAV 也不包含關閉鍵（用 `Esc` 關閉）。4 個 log 都沒有 `ring_at=close`。
- 類似影片與選集的卡片、季選單在 UX-DETAIL-KEYNAV 合併後可以取得鍵盤焦點。本報告一起測。

## REQ-STY-010 (3)：焦點框

每張截圖前最後 1 行 `[ui] layout details` 的 `ring_at=` 與 `ring=`（從 log 複製）：

| 元素 | 按鍵與 log | 窄版 1248x720 | 寬版 1280x720 |
|---|---|---|---|
| 播放鍵 | 開啟時 | `ring_at=play:242,482,134,50:7 ring=2:ffffffff` | `ring_at=play:225,518,134,50:7 ring=2:ffffffff` |
| 集的列 | `↓`，`focus page=details episode=1` | `ring_at=play:242,74,134,50:7;episode:231,507,786,136:4 ring=2:ffffffff` | `ring_at=play:225,110,134,50:7;episode:214,545,853,136:4 ring=2:ffffffff` |
| 我的清單 | `Tab`，`details focus=mylist` | `ring_at=mylist:374,483,48,48:round ring=2:ffffffff` | `ring_at=mylist:357,519,48,48:round ring=2:ffffffff` |
| 「更多」 | `Tab`，`details focus=more` | `ring_at=more:946,602,40,27:2 ring=2:ffffffff` | `ring_at=more:971,640,40,27:2 ring=2:ffffffff` |
| 季選單 | `Tab`，`details focus=season` | `ring_at=season:815,592,204,36:2 ring=2:ffffffff` | `ring_at=season:865,630,204,36:2 ring=2:ffffffff` |
| 預告項目 | `Tab`，`details focus=trailer` | `ring_at=trailer:226,425,252,175:7 ring=2:ffffffff` | `ring_at=trailer:209,463,252,175:7 ring=2:ffffffff` |
| 第 2 個預告 | `Tab`，`details focus=trailer index=1` | `ring_at=trailer:488,425,252,175:7 ring=2:ffffffff` | `ring_at=trailer:471,463,252,175:7 ring=2:ffffffff` |
| 選集的卡片 | `Tab`，`details focus=collection index=0`（fmn、fmw） | `ring_at=collection:229,314,255,283:4 ring=2:ffffffff` | `ring_at=collection:212,352,278,296:4 ring=2:ffffffff` |
| 類似影片的卡片 | `Tab`，`details focus=similar index=0`（fsn、fsw） | `ring_at=similar:229,397,255,283:4 ring=2:ffffffff` | `ring_at=similar:212,299,278,296:4 ring=2:ffffffff` |
| 回到播放鍵 | `Tab`，`details focus=play` | `ring_at=play:242,482,134,50:7 ring=2:ffffffff` | `ring_at=play:225,518,134,50:7 ring=2:ffffffff` |

- `[ui] layout details` 行的 `ring=` 只有 2 種值：4 個 log 共 332 行：有框時 `2:ffffffff`（306 行），沒有框時 `-`（26 行，見「其他」）。
- fmn、fmw 的 89853 沒有「更多」與季選單：`Tab` 的順序是 mylist、trailer、`collection index=0`、`similar index=0`、play。

截圖判讀：

| 元素 | 截圖 | 結果 |
|---|---|---|
| 播放鍵 | 白色圓角方框，在按鈕外側，和白底的按鈕之間有深色間隙 | PASS |
| 我的清單 | 白色圓圈，和圓形鍵同心，在按鈕外側 | PASS |
| 集的列 | 白色圓角方框，畫在列的範圍內，框住編號、縮圖、標題與時間 | PASS |
| 「更多」 | 白色小圓角方框，框住「更多」2 個字 | PASS |
| 季選單 | 白色圓角方框，貼著「第 1 季」的選單按鈕 | PASS |
| 預告項目 | 白色圓角方框，框住縮圖與標題 | PASS |
| 選集、類似影片的卡片 | 白色圓角方框，貼著卡片，圓角和卡片相同 | PASS |
| 圓形關閉鍵 | 沒有鍵盤焦點 | 未驗證（見上方說明） |

- 所有的框都是白色實線，沒有紅色系。

## 首頁的焦點不變

| 條件 | 來源 | 結果 |
|---|---|---|
| regress | platform `docs/test-reports/UX-DETAIL-FOCUS.md`：`summary pass=16 diff=0`，`load_max` 9.58 | PASS（引用） |
| 之後的合併 | `docs/test-reports/UX-DETAIL-KEYNAV.md` 與 `docs/test-reports/X1-windows-mfprobe.md` 的 regress 也是 `summary pass=16 diff=0` | PASS（引用） |

- qa 沒有自己跑 regress。

## 單元測試、服務請求

- 引用 `docs/test-reports/.merge-PR-435.log`：`browse_details::tests::focus_rings_white_in_shape ... ok`，`test result: ok. 1029 passed; 0 failed`，另一組 `24 passed; 0 failed`。
- 4 個 log 的 `http` 都是 0 行。請求只有 `[fake]` 行。

## 和 platform 報告不同的地方

- platform 只測寬版 1280x720 的 89203（播放鍵、我的清單、集的列）。本報告測窄版與寬版，涵蓋 8 種元素。
- 寬版的值和 platform 相同：`play:225,518,134,50:7`、`mylist:357,519,48,48:round`。集的列寬 853，和 platform 相同。y 不同：platform 是 552，本報告是 545。片與捲動位置不同。

## 其他

觀察，不在本任務的驗收：

- 焦點移到畫面外的卡片時，捲動途中的 layout 行是 `ring_at=- ring=-`（fmn 11 行，fmw 15 行，fsn 與 fsw 0 行）。捲到卡片後是 `ring=2:ffffffff`。預告項目在畫面外時，`ring_at=` 照樣印出座標（例如 fmn 的 `trailer:226,750,252,175:7`，y 超過視窗高 720）。2 種元素的 log 寫法不同，畫面沒有問題。
- 按 `↓` 後頁面往下捲，播放鍵的框留在 y 74（窄版），在詳細頁上緣 112 之外，畫面只顯示框的下半部。設計文件寫明 2 個框同時存在，不判定問題。
- 頁面捲動後，圓形關閉鍵在資訊區上面只看得到 X，看不到圓。原因：圓的底色和資訊區的底色相同（rgb(24, 24, 24)，UX-DETAIL-HERO 設計文件 1.5）。
- 本報告的截圖中，圓形關閉鍵沒有蓋住卡片文字。platform 報告記的「窄版捲到中間時蓋住選集卡片的角標」，本報告沒有重現那個捲動位置。

## v0.8.0-rc.1 重測

- **版本：** v0.8.0-rc.1（`9c0ecc6a`）
- **執行檔：** `~/.local/bin/omniplay-rc`（32008832 bytes，sha256 開頭 `e2048f3e18e79532`，`--version` 印 `omniplay 0.1.0 (9c0ecc6a)`）
- **判定：** PASS
- **日期：** 2026-12-22 21:24
- **執行環境：** 和上方相同。每次用新的暫時 `HOME` 與 4 個 `XDG_*`，開視窗的指令加主 tree 的 `tools/headless.sh`。假資料取自 `9c0ecc6a` 的 `tests/fixtures/browse`，和 main 實測用的相同（`diff -r` 沒有差別）。
- **腳本：** 和上方的 fsn、fsw、fmn、fmw 相同（同一份 `run.sh`，只換執行檔與假資料的路徑）。4 次的結束碼都是 0，`panic`、`unknown action`、`script: bad` 都是 0 行。
- **程式碼：** `a25d367d` 到 `9c0ecc6a` 之間，`src`、`tools`、`tests`、`Cargo.*` 沒有改動。

比對方法：把 main 與 rc.1 的 log 去掉時間與毫秒數後比較。

| 次 | `[browse]` 與 `[fake]` 的事件行（main/rc） | 每個按鍵前的穩定 layout 行 | 最後的 layout 行 |
|---|---|---|---|
| fsn | 96/96，相同 | 22/22 相同 | 相同 |
| fsw | 96/96，相同 | 22/22 相同 | 相同 |
| fmn | 91/91，相同 | 22/22 相同 | 相同 |
| fmw | 91/91，相同 | 22/22 相同 | 相同 |
- 捲動動畫中途的 layout 行有幾 px 的差異，這是取樣時間不同。每個按鍵前與最後的 layout 行都相同。
- 截圖 fsw-3：焦點在演員的「更多」上，有白色焦點框。播放鍵沒有焦點框。
