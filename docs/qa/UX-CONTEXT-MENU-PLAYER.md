# qa 報告：UX-CONTEXT-MENU-PLAYER

- **Issue：** #371
- **合併 commit：** `a17a5b2b`（0.7.0）。執行檔用 `git archive` 取出後 build，31579368 bytes，和 platform 的報告相同。
- **日期：** 2026-12-21
- **方式：** issue #371 的驗收 1、2（REQ-UX-076 (1)～(7)、REQ-UX-073 的共通規則）。`test-play 40` 1 次，`browse --fake` 2 次。
- **執行環境：** 每次用新的暫時 `HOME` 與 4 個 `XDG_*`。開視窗的指令加主 tree 的 `tools/headless.sh`，視窗 1280x720。設 `NFVIEW_UI_LAYOUT=1`，右鍵用腳本動作 `rtap=`。假資料取自 `a17a5b2b` 的 `tests/fixtures/browse`。只用 Sintel 與假資料，沒有送服務的請求。
- **截圖：** 4 張（視窗 3 張、全螢幕 1 張），只在 qa scratchpad，判讀後刪除。
- **3 次的結束碼都是 0。** `panic` 與 `unknown action` 都是 0 行。

## 結果：PASS

## REQ-UX-076

腳本 tp 是 `test-play 40`。選單開啟後按 1 次下鍵，焦點在第 1 項。

| 條件 | 腳本 | log 或截圖 | 結果 |
|---|---|---|---|
| (1) 影片畫面按右鍵 | tp t=3 `rtap=400,200` | `context open at=player items=pause,tracks,fullscreen,back`。選單開著時 `sync` 行照常出現，t=7.8 暫停時的位置是 6.420s，播放時間持續增加 | PASS |
| (2) 控制列上按右鍵 | tp t=6 `rtap=600,660` | t=6.0～7.0 之間沒有 `context open` | PASS |
| (3) 選 `pause` | tp t=7、t=9 | `pick=pause`，`pause via=context pos=6.420s`。再開選單，截圖 b 的第 1 項是「播放」。再選一次，`play via=context pos=6.421s` | PASS |
| (4) 選 `tracks` | tp t=11 | `pick=tracks`，`menu panel open focus=Subs`，內容和按 `A` 的面板相同（音軌 en，字幕 11 項）。t=13 `Esc` 關閉 | PASS |
| (5) 選 `fullscreen` | tp t=21、t=29 | `fullscreen=true via=context latency=15.2ms`，`geometry fs=true size=1920x1080`。全螢幕的截圖 d 第 3 項是「離開全螢幕」。選它：`fullscreen=false via=context latency=6.6ms`，回到 1280x720 | PASS |
| (6) 選 `back` | tp t=31；bw | tp：`pick=back`，`quit via=context`（`test-play` 的返回就是結束）。bw：`back via=context`，`play end ... via=context license released`，回到首頁 | PASS |
| (7) 2 個 `rtap` 間隔 0.1 秒 | tp t=15、t=15.1 | `reason=reopen` 後在新位置開選單。之後沒有 `fullscreen=` 行 | PASS |
| (7) 全螢幕開選單停 5 秒 | tp t=23～29.6 | 這段時間沒有 `bar hidden`。截圖 d（t=24）有控制列。t=29.6 選單關閉後才印 `bar hidden (idle 6566ms)`，接著 `bar shown` | PASS |

## REQ-UX-073 的共通規則（播放畫面）

| 規則 | 腳本 | log 或截圖 | 結果 |
|---|---|---|---|
| 選單開在游標位置 | tp | `layout context menu=400,200,188,152 anchor=400,200`。截圖 b 的選單左上角在 (400,200) | PASS |
| 選單在視窗內（視窗） | tp t=17 `rtap=1275,600` | `menu=1087,448,188,152 anchor=1275,600 window=1280,720`，往左上開。截圖 c 的 4 個邊都在視窗內，沒有蓋到控制列 | PASS |
| 選單在視窗內（全螢幕） | tp t=23 | `menu=400,200,188,152 window=1920,1080`。截圖 d 的選單在畫面內 | PASS |
| `Esc` 關閉 | tp t=5 | `reason=esc` | PASS |
| 點選單外面關閉，不觸發元件 | tp t=16 點畫面；t=18 點播放鍵（42,668）；bw t=10 點播放鍵 | 都是 `reason=outside`。t=18 與 bw 之後沒有 `pause via=` 或 `play via=` 行，播放狀態不變 | PASS |
| 失去焦點時關閉 | tp t=19.5 `window-focus=off` | `reason=focus` | PASS |
| 載入畫面不開選單 | bl：`start-delay=5`，載入畫面時在 2 處按右鍵 | `loading show kind=play` 到 `loading hide reason=cancel` 之間沒有 `context open`（整個 log 0 行） | PASS |
| log 不印片名與 id | tp、bw | `context` 行只有位置、項目代號與原因 | PASS |
| 樣式 | 截圖 a～d | 深灰底白字，只用中性色，和選片畫面的選單相同 | PASS |

## 驗收條件

| 條件 | 結果 |
|---|---|
| 1 | PASS，見上面 2 個表 |
| 2 | PASS，視窗與全螢幕各有截圖判讀 |
| 3、4、5（單元測試、build、test、clippy、regress、PR check、PR 說明） | platform 已驗證，見 `docs/test-reports/UX-CONTEXT-MENU-PLAYER.md`（passed 981，failed 0） |
