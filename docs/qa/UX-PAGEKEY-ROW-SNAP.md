# UX-PAGEKEY-ROW-SNAP 驗收（#1141，qa-p）

**qa-p：** PASS

- 版本：omniplay 0.25.0 (efb53991)（`--version` 輸出）
- 日期：2026-12-27
- 結論：#1141 的驗收條件 1 到 6 都實測通過。加速度最大值 19,557 px/s²，低於 20,000 px/s²（驗收 4）。驗收 7 到 9 沒有實測，見下。
- 未執行的條件：
  - 驗收 7（滾輪、慣性、方向鍵的對齊不變）：未執行。`NFVIEW_UI_SCRIPT` 的操作表沒有滾輪動作，也沒有改之前的執行檔可比對。
  - 驗收 8（單元測試）：未執行。`cargo test` 不在 qa-p 的指令清單內。
  - 驗收 9（CI 的 `cargo test`）：未重跑。下面只引用 PR #1143 review 留言的 CI 結果（arch、linux、regress-index、windows 都是 pass），這不是本次實測。
  - Netflix 失效列與 `yt-play` 的未登入檢查：#1141 的驗收條件沒有要求看這些，不執行。

## 指令與設定

- 執行檔：`./target/release/omniplay`，`browse --fake tests/fixtures/browse`。設定目錄是暫時的，沒有任何帳號。
- 每次指令都加了 `NFVIEW_UI_LAYOUT=1`。這不在 qa-p 清單的假狀態變數內，屬於偏離。原因：YouTube 的 `[ui] scroll` 行只在這個變數為 1 時印出（`src/browse.rs` 約 10013 行，`layout_log`）。沒有這行就無法做驗收 4 的計算。
- 進入 YouTube 頁用 `tap=631,40`。Netflix 啟用後，頁籤的位置是 596 到 667 之間。
- 截圖只看 1 張（`f-pd-570.png`，在 `<work>`）。
- 腳本主要序列：`2:tap=631,40;3:key=end;6:key=end;9:key=home;11:key=pagedown;14:key=pageup;17:key=q`。另有其他序列，用來分開取得 Page Down 與 End 的 log。

## 加速度（驗收 4，依 REQ-UX-068 (8)）

算法：速度 = 相鄰 2 行 `[ui] scroll page` 的 pos 差 ÷ ms 差。加速度 = 相鄰 2 個速度的差 ÷ 時間差（取兩個速度樣本中點的時間差）。取絕對值最大。計算是從 log 行人工算的。log 的 pos 只到小數 2 位，估計誤差約 ±70 px/s²。

| 按鍵與起點 | 目標（px） | 最大 \|加速度\|（px/s²） |
|---|---|---|
| Page Down，頂端，列數 12 | 500.00 | 19,518 |
| Page Down，頂端，列數 20（Home 之後） | 570.00 | 19,506 |
| Page Down，570（截圖那次） | 570.00 | 19,460 |
| Page Up，570 | 0.00 | 19,495 |
| End，頂端，列數 12 | 500.00 | 19,497 |
| End，500，列數 20 | 1308.00 | 19,535 |
| Home，1308 | 0.00 | 19,557 |
| Home，1308（第 2 次） | 0.00 | 19,523 |

最大值：19,557 px/s²（Home，1308 到 0）。低於 20,000 px/s²。驗收 4 的加速度條件通過。

## 逐條驗收

### 驗收 1：可視高度 640、列高 190，從頂端 Page Down，target 570，pos 單調，之後沒有對齊

- 指令：上面的主要序列（先 End、End、Home 再 Page Down），log 行 `[ui] scroll page pos=0.00 target=570.00 ms=0.00` 起，最後 `pos=570.00 target=570.00 ms=679.54`。
- 觀察：pos 每行都增加，沒有往回。動畫結束後到下一個按鍵之前沒有 `[ui] scroll` 行。
- 注意：只在頂端按 1 次 Page Down（列數 12）時，target 是 500.00，停在底端。底端是 6 列 × 190 − 640 = 500，與規則一致。
- 結果：通過。
- 未執行：單元測試 `page_keys_go_straight_to_a_row`（驗收 8）。

### 驗收 2：Page Down 取不超過 1 個可視高度的最遠列間位置；到底端時是底端

- 頂端，底端在 1308：Page Down 的 target 是 570.00，沒有直接到 1308。
- 頂端，底端在 500（列數 12）：target 500.00，等於底端。
- End（列數 12）：500.00，等於底端。
- End（列數 20）：1308.00，等於底端。
- 570 的 Page Up：target 0.00。
- 結果：通過。log 不印列間位置，570 = 3 × 190 與 500 = 6 × 190 − 640 只是從數字推算，與列高 190 一致。

### 驗收 3：從 570 按 Page Up，target 是 0

- 指令：`2:tap=631,40;3:key=end;6:key=end;9:key=home;11:key=pagedown;14:key=pageup;17:key=q`。
- 觀察：`[ui] scroll page pos=570.00 target=0.00 ms=0.00`，最後 `pos=0.00 target=0.00 ms=691.20`。
- 結果：通過。

### 驗收 4：1 次按鍵的 pos 只往 1 個方向變化；停下後沒有對齊；加速度 ≤ 20000 px/s²

- 每一種按鍵的 log 中，pos 都只往同一方向變化（Page Down、End 往下增加；Page Up、Home 往上減少）。
- 每次動畫在 target 停下後，到下一個按鍵之前沒有 `[ui] scroll` 行，所以沒有對齊動畫。
- 加速度：見上表，最大 19,557 px/s²。
- 結果：通過。

### 驗收 5：有下一頁時 End 的目標是當時的底端；下一頁到達後位置不變；再按 End 到新的最後 1 列

- 第 1 次 End（t = 3.0 秒，列數 12）：target 500.00。
- 下一頁在 t = 3.202 秒到達（`more=true`，列數 20，`end=1`）。pos 停在 500.00。到達後的 `[ui] scroll` 行是同一段動畫的尾巴，最後是 `pos=500.00 target=500.00 ms=651.78`。位置不變。
- 第 2 次 End（t = 6.0 秒）：target 1308.00，動畫停在 1308.00。
- 注意：log 只印 target 的數字。1308.00 是新的底端（同一時間的 layout 行有 `end=1`）。log 無法判斷它是否等於「最後 1 列」的列間位置。規則上是底端，所以記為通過；若 qa 要看列的位置，需要另外的觀察。
- 結果：通過。

### 驗收 6：焦點在新的可視範圍內，同一欄，卡片完整在畫面內

- 指令：Page Down 到 570 後截圖（`f-pd-570.png`）。layout 行是 `focus=6 scroll=570`，焦點在第 4 列第 1 欄。
- 觀察：截圖中焦點卡片在左上，白框約 x 289 到 498、y 115 到 235，完整在可視範圍內。左欄沒有被切掉的卡片。
- 結果：通過。

### 驗收 7：滾輪、慣性、方向鍵的對齊行為不變

- 未執行。原因見上方「未執行的條件」。

### 驗收 8：單元測試涵蓋第 1、3、5 點，`end_key_asks_for_the_next_page_once` 已改寫

- 未執行。`cargo test` 不在指令清單內。實測的觀察已涵蓋第 1、3、5 點的行為，但沒有比對測試內容。

### 驗收 9：CI 的 `cargo test` 通過（linux 與 windows）

- 未重跑。引用 PR #1143 review 留言的 CI：arch pass、linux pass、regress-index pass、windows pass。

### 驗收 10：不使用任何服務的商標、標誌、品牌配色與專用字型

- 截圖（`f-pd-570.png`）：卡片與導覽列都是 omniplay 既有的樣式。沒有服務標誌，也沒有紅色品牌配色。
- 導覽列的「YouTube」是既有的文字標籤。本次 review 列出的改動只有 3 個檔（`src/browse_youtube.rs` 與兩份設計文件），沒有動到這個標籤。
- 結果：通過（觀察）。

## 其他

- Netflix 失效列的 3 步流程：#1141 的驗收條件沒有要求看 Netflix 失效列的文字，不執行。
- 沒有出現錯誤、panic 或未知的按鍵名稱。所有腳本都正常結束（`quit via=Q`）。
