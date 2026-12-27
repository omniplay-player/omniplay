# Y-BROWSE-PAGEKEYS 驗收（#893，qa-p）

**qa-p：** FAIL

- 版本：`omniplay 0.24.0 (3fdce1f5)`，主 tree 的 release 執行檔。
- 日期：2026-12-27
- 結論：Netflix 首頁、YouTube 搜尋結果、觀看頁推薦清單、搜尋框通過。YouTube 首頁不通過：`Page Down` 先捲到 640，停下後往回捲到 570。
- 未執行的條件：驗收 1～3 的單元測試（允許的指令沒有 `cargo test`）。下面只用實際視窗檢查它們描述的行為。

## 失敗項目：YouTube 首頁的 `Page Down` 會往回捲

重現步驟（資料已全部載入，20 張卡片）：

```
tools/headless.sh env NFVIEW_UI_LAYOUT=1 NFVIEW_UI_SCRIPT='2:tap=631,40;3:key=arrowdown;3.2:key=arrowright;3.4:key=arrowright;3.6:key=end;5:key=home;7:key=pagedown;9:shot=<work>/yt6.png;9.3:key=q' ./target/release/omniplay browse --fake tests/fixtures/browse
```

log：

```
[ui] scroll page pos=0.00 target=640.00 ms=0.00
...
[ui] scroll page pos=640.00 target=640.00 ms=716.96
[ui] scroll page pos=622.54 target=570.00 ms=16.42
[ui] scroll page pos=608.06 target=570.00 ms=33.09
...
[ui] scroll page pos=570.00 target=570.00 ms=183.17
```

- 驗收 4 (1)：最後的位置是 570，不是 1 個可視高度（640）。
- 驗收 4 (4)：1 次按鍵的 `pos` 先增加到 640，再減少到 570。方向不是單一方向。
- 回捲的第 1 行在 16.42 ms 移動 17.46 px，約 1.06 px/ms。從靜止起算，估計加速度約 64000 px/s²，超過 20000 px/s²。這是依新動畫的 `ms` 估算的值。
- 推測原因：REQ-YT-182（捲動停在列與列之間，列高 190，570 = 3 列）在按鍵捲動停下後做對齊。REQ-PLAY-079 與 REQ-YT-182 在這裡衝突，要由 pm 或 sa 決定以哪一個為準。一個可能的修法是讓按鍵的 `target` 直接取列間位置。

相關現象（資料還有下一頁時）：`Page Down` 或 `End` 的 `target` 是當時的底端 500。下一頁到達後，位置再從 500 移到 570。方向沒有反轉。設計文件第 4 節寫「下一頁到達時，位置與焦點不變」，實際位置有改變。

## 驗收 4 各頁結果

共同指令格式：`tools/headless.sh env [NFVIEW_UI_LAYOUT=1] NFVIEW_UI_SCRIPT='<腳本>' ./target/release/omniplay browse --fake tests/fixtures/browse`。假資料模式，暫時的設定目錄。視窗 1280x720。

### Netflix 首頁（合併模式）：通過

腳本：`arrowdown`、`arrowright`、`pagedown`、`pageup`、`end`、`end`、`home`、`home`、`q`。

| 按鍵 | log | 結果 |
|---|---|---|
| 起點 | `focus row=1 col=1` | 第 2 欄 |
| `Page Down` | `page key=PageDown scroll=728`、`focus row=4 col=1` | 移動 640（可視高度）。焦點卡片完整在畫面內 |
| `Page Up` | `page key=PageUp scroll=88`、`focus row=1 col=1` | 回到原本的位置 |
| `End` | `page key=End scroll=2079`、`focus row=11 col=1` | 到最後 1 列 |
| `End`（在底端） | `scroll=2079`、`row=11 col=1` | 不動 |
| `Home` | `page key=Home scroll=0`、`focus row=0 col=1` | 到第 1 列 |
| `Home`（在頂端） | `scroll=0`、`row=0 col=1` | 不動 |

這份假資料的 Netflix 首頁沒有直向的下一頁，所以「送出 1 個下一頁的請求」在這頁沒有檢查。

動畫（另 1 次執行，從頂端按 `Page Down`）：`pos` 由 0.00 單向增加到 640.00，`target=640.00`，`ms=724.20`。最大加速度約 19500 px/s²。速度取相鄰 2 行，時間差取 2 個區間中點的距離。如果時間差改取後 1 個區間，有 1 點算出約 21300 px/s²（該畫格間隔 15.26 ms）。

### YouTube 首頁：不通過

- `Page Down`：見上面的失敗項目。
- `End`（有下一頁時）：log 有 1 行 `youtube request page=home more=true`，回覆 `cards=8 next=false`。焦點在按下時已載入的最後 1 列、第 2 欄。
- 第 1 欄的執行：`Page Up` 回到頂端。全部載入後 `End` 到最後 1 列，畫面顯示「沒有更多影片」。再按 `End`，畫面不變。`Home` 回到第 1 列。
- `Home` 由 570 到 0.00：`pos` 單向減少。
- `Page Down` 停下後，焦點在第 2 欄的卡片，完整在畫面內。

### YouTube 搜尋結果：通過

- `Page Down`：`target=576.00`（可視高度），`pos` 單向增加到 576.00。最大加速度約 19500 px/s²。焦點從 `focus=1` 到 `focus=4`。這頁只有 1 欄。
- `Page Up`：`target=0.00`，`pos` 單向減少到 0.00，焦點回到 `focus=1`。
- `End`：焦點到已載入的最後 1 張（第 10 張）。log 有 1 行 `youtube request page=search more=true`，回覆 `cards=4 next=false`。
- 再按 `End`：到新的最後 1 張，畫面顯示「沒有更多影片」。
- `Home`：回到第 1 張。再按 `Home`，畫面不變。

### 觀看頁的推薦清單：通過

進入方式：在首頁卡片按 `Enter`，按展開卡左下的展開鈕，再關閉展開卡。滑鼠停在右邊（`hover=1100,500`）。

- `Page Down`：`[ui] scroll related` 的 `target=592.00`（可視高度），`pos` 單向增加到 592.00。最大加速度約 19600 px/s²。焦點 `related#6`，完整在畫面內。
- `Page Up`：`target=0.00`，`pos` 單向減少到 0.00，焦點 `related#0`。
- `End`：焦點到第 20 張（`related=20`，最後 1 張）。再按 `End`，畫面不變。
- `Home`：回到第 1 張。再按 `Home`，畫面不變。
- 這份假資料的推薦清單沒有下一頁。

### 搜尋框（驗收 3、驗收 4 (5)）：通過

在 YouTube 搜尋頁輸入 `abc` 並送出，讓結果可以捲動。再按 `/` 回到輸入框。

- 按 `Home`，再輸入 `z`：框內是 `zabc`。游標移到了開頭。
- 按 `End`，再輸入 `y`：框內是 `zabcy`。游標移到了結尾。
- 按 `Page Down`、`Page Up`：沒有任何 `[ui] scroll` 行，結果清單的位置不變。

## 觀察（不列入判定）

- 展開卡播放中，在觀看頁按 `Page Down`，推薦清單沒有捲動。關閉展開卡後可以捲動。`docs/usage.md` 寫「播放中，按鍵給播放器」，REQ-PLAY-079 沒有說明這個情況。請 pm 確認是否符合預期。
- 設計文件第 3 節寫 1 個可視高度（640）約 0.4 秒。實測到完全停下是 724 ms。
- 訂閱頁、播放清單頁、留言區不在驗收 4 的清單，這次沒有測。

## 測試過程的備註

- 有 2 次執行是測試腳本的錯誤（`q` 被輸入框或展開卡接走，視窗沒有關閉）。已停止這 2 個程序，沒有拿它們的結束行為當結果。
