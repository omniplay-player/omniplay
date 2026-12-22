# qa 報告：UX-DETAIL-FILL

- **Issue：** #379（PR #380）
- **合併 commit：** `9c9e0fb7`（0.7.0）。執行檔：用 `git archive` 取出後 build，31454152 bytes，和 platform 的報告相同。
- **日期：** 2026-12-21
- **方式：** issue #379 的驗收 1（REQ-UX-011、077、078、079）。`browse --fake` 7 次。
- **執行環境：** 每次用新的暫時 `HOME` 與 5 個 `XDG_*`。開視窗的指令加主 tree 的 `tools/headless.sh`，視窗 1280x720。設 `OMNIPLAY_NO_AUDIO=1` 與 `NFVIEW_UI_LAYOUT=1`。假資料取自 `9c9e0fb7` 的 `tests/fixtures/browse`。只用假資料與公開測試內容，沒有送服務的請求。
- **腳本（d1～d5）：** 選設定檔，搜尋完整片名，開詳細頁。t=11 按 `→`，t=13 按 `Tab`。t=10、12、14 截圖。最後按 `Esc` 與 `Q`。
- **截圖：** 只在 qa scratchpad，判讀後刪除。

## 結果：PASS

| 次 | 測試片 | `[ui] layout details`（摘要） | `→` 後 | `Tab` 後 | 截圖 |
|---|---|---|---|---|---|
| d1 | 89201 電影 沒有進度 | `progress=-`，`buttons=play:172,256,124,40;mylist:304,257,38,38`，`line1=text,text line2=badge`，`right=-` | `details focus=mylist` | `details focus=play` | 「播放」。第 1 行「2026　1 小時 30 分鐘」，第 2 行分級框「保護級」。片名在播放鍵正上方，沒有空位 |
| d2 | 89202 電影 有進度 | `progress=0.333:30 分鐘/90 分鐘 bar=172,233,240,4`，`line1=text,text,badge line2=badge,text`，`right=演員,類型,電影性質` | `focus=mylist` | `focus=play` | — |
| d3 | 89203 影集 2 季 | `progress=-`，播放鍵寬 222，`season=menu` | `season index=1 number=2`，焦點不動 | `focus=mylist` | 「接續播放 第 1 季第 3 集」。沒有進度條，片名下移到播放鍵上方。集清單標題「集數」，季選單「第 1 季」 |
| d4 | 89204 影集 1 季 | 播放鍵寬 190，`season=name` | `focus=mylist` | `focus=play` | — |
| d5 | 89205 影集 目前這一集 | `progress=0.111:5 分鐘/45 分鐘`，`line1=text,text,badge line2=badge,text`，`episode=yes`，`right=演員,類型,節目性質`，`season=menu` | 沒有動作（第 2 季是最後 1 季），焦點不動 | `focus=mylist` | 「接續播放 第 2 季第 2 集」。進度條與「5 分鐘/45 分鐘」。第 1 行「2026　迷你影集　高畫質」，第 2 行「普遍級　虛構的分級原因」 |
| p2 | 89202，詳細頁按 `Enter` | `play request id=89202`，`play start position ... start_s=1800 (bookmark)` | — | — | `Esc`：`license released`，`page=details back from play` |
| p3 | 89203，詳細頁按 `Enter` | `play pick season=1 episode=3 id=89203103 resume=true`，`play request id=89203103 title=89203`，`start_s=900 (bookmark)` | — | — | 2 集都 `license released` |

| 驗收條件 | 判定 | 證據 |
|---|---|---|
| REQ-UX-011 播放鍵的文字 | PASS | 「播放」、「接續播放 第 1 季第 3 集」、「接續播放 第 2 季第 2 集」（截圖）。p3 播第 1 季第 3 集 |
| REQ-UX-077 (1)(2) 進度條與分鐘數 | PASS | 89202：0.333，30 分鐘/90 分鐘。89205：0.111，5 分鐘/45 分鐘。進度條 `bar=172,233,240,4` |
| REQ-UX-077 (3) 沒有進度時不留空位 | PASS | 89201、89203 是 `progress=-`。播放鍵都在 y=256。截圖的片名在播放鍵正上方 |
| REQ-UX-078 (1)～(3) 左欄 2 行與右欄 | PASS | 見上表的 `line1`、`line2`、`right` 與截圖 |
| REQ-UX-079 按鈕列與焦點 | PASS | 按鈕只有播放鍵與加入清單（`buttons=play;mylist`）。電影與 1 季：`→` 到加入清單。2 季：`→` 換季，`Tab` 到加入清單 |
| REQ-UX-012、013 不退步 | PASS | 季選單與集清單照常（`season=menu`／`name`，集有縮圖、集數、集名、長度、簡介、進度條） |
| 單元測試、test、clippy、regress、Actions | PASS | 引用 platform 的報告（passed 954，`summary pass=16 diff=0`） |
| log | PASS | 7 次結束碼都是 0，`panic` 0 行，`unknown action` 0 行 |

## 其他

- 89205 左欄的目前集寫成「第 2 季第 2 集：第 2 集：細節 2-2」，「第 2 集」重複。原因是假資料的集名本身有「第 2 集：」字首（platform 也記了）。Netflix 的集名格式 **[待觀察]**，帳號實測時確認。
- 影集的詳細頁剛開時，第 1 行 `layout details` 的播放鍵寬是 124（文字是「播放」）。集的資料到了以後變成 222 或 190。之後的截圖都是最後的寬度。
- 圖片區仍有按鍵提示（「Tab：換按鈕　Enter：播放　Esc：關閉」）。REQ-UX-083 的範圍，不在本任務。
- p3：bookmark 900 秒超過測試內容的長度，所以第 3 集開始後約 1.5 秒換到第 4 集（`play end ... via=next`）。這是假資料的設定，不影響本任務。
- Netflix 與 Disney+ 的新欄位是空值。REQ-UX-078 (6) 要用帳號確認，等 lead 安排租約。

## 原始資料

- qa scratchpad 的 `df/run.sh` 與各次的 log（本機，沒有 commit）。

## v0.7.0-rc.1 重測

- **版本：** v0.7.0-rc.1（`db917099`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `31af36fd17610953`）
- **判定：** PASS（不用帳號的範圍）
- **日期：** 2026-12-22 19:06～19:08
- **執行環境：** 每次用新的暫時 `HOME` 與 4 個 `XDG_*`。主 tree 的 `tools/headless.sh`，視窗 1280x720。設 `OMNIPLAY_NO_AUDIO=1`、`NFVIEW_UI_LAYOUT=1`。假資料取自 `db917099` 的 `tests/fixtures/browse`。只用假資料，沒有送服務的請求。負載：load average 27～43（其他 qa 助手同時在跑）。
- **腳本：** 和 main 的 d1～d5、p2、p3 相同，各 1 次。

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| REQ-UX-011 播放鍵的文字 | PASS | 截圖：d1「播放」，d2「接續播放」，d3「接續播放」，d5「接續播放」。p3：`play pick season=1 episode=3 id=89203103 resume=true`，`play request id=89203103 title=89203` |
| REQ-UX-077 (1)(2) 進度條與分鐘數 | PASS | d2：`progress=0.333:30 分鐘/90 分鐘 bar=172,233,240,4`。d5：`progress=0.111:5 分鐘/45 分鐘 bar=172,233,240,4` |
| REQ-UX-077 (3) 沒有進度時不留空位 | PASS | d1、d3、d4 是 `progress=-`。5 次的播放鍵都是 `play:172,256,124,40`。截圖的片名在播放鍵正上方 |
| REQ-UX-078 (1)～(3) 左欄 2 行與右欄 | PASS | d1：`line1=text,text line2=badge`，`right=-`。d2：`line1=text,text,badge line2=badge,text`，`right=演員,類型,電影性質`。d5：`episode=yes`，`right=演員,類型,節目性質` |
| REQ-UX-079 按鈕列與焦點 | PASS | `buttons=play:172,256,124,40;mylist:304,257,38,38`。d1、d2、d4：`→` 後 `details focus=mylist`，`Tab` 後 `details focus=play`。d3：`→` 後 `season index=1 number=2`，`Tab` 後 `details focus=mylist`。d5：`→` 後沒有動作，`Tab` 後 `details focus=mylist` |
| 從詳細頁播放（p2、p3） | PASS | p2：`play request id=89202`，`start_s=1800 (bookmark)`，`license released`，`page=details back from play id=89202`。p3：`start_s=900 (bookmark)`，2 集都 `license released` |
| 單元測試 | PASS | 引用 rc 的 `cargo test`（`docs/releases/v0.7.0-rc.1.log`）：`browse_details::tests::` 的 `details_progress_fixtures`、`info_and_right_lines`、`progress_text`、`button_row`、`button_row_keys` 都是 `ok`。lib `1024 passed; 0 failed; 4 ignored`，執行檔的測試 `24 passed` |
| log | PASS | 7 次的結束碼都是 0，`panic` 0 行，`unknown action` 0 行 |

其他驗收引用 main 的結果（本報告上方）。

- **和 main 不同：** 影集的播放鍵只寫「接續播放」，不寫季與集。播放鍵的寬一直是 124。main 的 d3 是「接續播放 第 1 季第 3 集」，寬 222。main 的 d4 寬 190。原因是 UX-DETAIL-WEBTEXT 依新的 REQ-UX-011 拿掉了季與集（`docs/qa/UX-DETAIL-WEBTEXT.md`）。rc 的結果符合 `db917099` 的 REQ-UX-011。p3 播的集和 main 相同。
- 89205 的集名列仍是「第 2 季第 2 集：第 2 集：細節 2-2」。和 main 的觀察相同，原因是假資料的集名。
- 截圖判讀後已刪除。
