# DEF-CSD-BAR-DOUBLE 驗收（#1152，qa-p）

**qa-p：** PASS

- 版本：omniplay 0.25.0 (cacd011e)
- 日期：2026-12-27
- 結論：issue #1152 的實測驗收第 1～3 點在無頭 Wayland 下通過。設定檔按鈕雙擊不最大化，log 沒有 `window toggle maximize`。導覽列空白處雙擊會最大化與還原。REQ-UX-101 (5) 的分頁、搜尋框、設定檔按鈕，拖 20 px 與雙擊都沒有觸發移動或最大化，分頁與按鈕仍照常作用。本次只判 #1152 的 1～3 點，不判 #898。
- 未執行的條件：
  - REQ-UX-101 (1) 拖曳門檻：未測 4 px 不移動的負向測試。只做 20 px 的正向對照（見驗收 3，R5 的第 10 步）。
  - REQ-UX-101 (3) 最大化、還原、最小化按鈕：未測。本次只用雙擊。
  - REQ-UX-101 (4) 關閉方式（× 按鈕、Alt+F4、`Q`）：未測。R5 的 `close` 是腳本關閉視窗，不是按 ×。
  - REQ-UX-101 (6) 鍵盤焦點順序：未測。
  - REQ-UX-101 (h) 全螢幕時的導覽列：未測。
  - REQ-UX-100 的 `decorations=server` 分支（視窗管理器畫系統標題列）：未測。本機是 `decorations=client`。
  - X11 與 Windows：未測。本機是 Wayland。
  - 截圖的視覺判斷：未做。本次結論只依 log。截圖已存到 work 目錄，檔名見下。
  - Netflix 登入失效列的 3 步（`NFVIEW_FAKE_AUTH_EXPIRED`）：未執行。第 1～3 點沒有要求看失效列的文字，所以不需要。
  - 需要帳號、瀏覽器或使用者桌面的項目：未執行（要互動的 qa）。

## 執行環境與注意事項

- 指令格式：`tools/headless.sh env NFVIEW_UI_LAYOUT=1 NFVIEW_UI_SCRIPT='<腳本>' ./target/release/omniplay browse --fake tests/fixtures/browse`。`<work>` 代表 work 目錄的絕對路徑。
- 座標取自 `[ui] layout bar` 那行。1280 寬時：設定檔按鈕 `profile@993,18,91,44`，中心 (1038, 40)。空白處用 (750, 40)，位於 `youtube@596,18,71,44` 與 `search@912,18,75,44` 之間。分頁 `shows@118,18,64,44`，中心 (150, 40)。搜尋框 `search@912,18,75,44`，中心 (949, 40)。
- 雙擊：2 個 `tap=`，時間相隔 0.12 s。log 的時間戳確認間隔（例如 3.000 與 3.120）。
- 同一個暫存目錄跨次執行保留 `settings.json` 的視窗狀態與 `services.json` 的設定檔記憶。R3 的起點是 R2 留下的 `state=maximized`。R5 的起點是 R3 留下的 `state=maximized`。
- 版本行：`omniplay 0.25.0 (cacd011e)`。
- 結束碼：工具沒有回報非 0 結束碼。這裡只依工具的輸出判斷，沒有另外查結束碼。

## 驗收 1：設定檔按鈕雙擊（issue 實測第 1 點）

R1（第 1 次，腳本先按 Enter）：

- 指令：`env NFVIEW_UI_LAYOUT=1 NFVIEW_UI_SCRIPT='2:key=enter;3:tap=1038,40;3.12:tap=1038,40;6:shot=<work>/r1-profile-dblclick.png;8:key=q'`
- 觀察：
  - 2.002 按 Enter，開了電影的詳細頁（`page=details open ... kind=movie`）。設定檔已記住 #1，所以沒有出現選單。這次的起點不是首頁。
  - 3.000 tap，3.031 `nav=profile via=click`，接著 `page=home back top=0` 與 `profile service=netflix menu switch count=4`。
  - 3.120 tap 落在設定檔選單上，之後沒有 `window toggle maximize`。
- 結果：有 `nav=profile via=click`。沒有 `window toggle maximize`。通過。

R1b（第 2 次，從首頁開始）：

- 指令：`env NFVIEW_UI_LAYOUT=1 NFVIEW_UI_SCRIPT='3:tap=1038,40;3.12:tap=1038,40;6:shot=<work>/r1b-profile-dblclick-home.png;8:key=q'`
- 觀察：
  - 3.002 tap，3.047 `nav=profile via=click`，`profile service=netflix menu switch count=4`。
  - 3.120 tap，之後沒有 `window toggle maximize`。
- 結果：有 `nav=profile via=click`。沒有 `window toggle maximize`。通過。

判定：驗收 1 通過（2 次執行，都通過）。

## 驗收 2：導覽列空白處雙擊（issue 實測第 2 點）

R2（起點 normal）：

- 指令：`env NFVIEW_UI_LAYOUT=1 NFVIEW_UI_SCRIPT='3:tap=750,40;3.12:tap=750,40;6:shot=<work>/r2-bar-empty-dblclick.png;8:key=q'`
- 觀察：
  - 3.003 tap，3.120 tap。
  - `[ui] window toggle maximize`。
  - `[ui] layout bar rect=0,0,1920,80`，視窗變成 `inner=1920x1080`。
  - `[ui] window save screen=browse state=maximized size=1280x720 pos=-`。
- 結果：有 `window toggle maximize` 與 `state=maximized`。通過。

R3（起點 maximized，連續 2 組雙擊）：

- 指令：`env NFVIEW_UI_LAYOUT=1 NFVIEW_UI_SCRIPT='3:tap=750,40;3.12:tap=750,40;6:tap=750,40;6.12:tap=750,40;9:shot=<work>/r3-bar-empty-dblclick-x2.png;11:key=q'`
- 觀察：
  - 起點：`[ui] window restore screen=browse state=maximized size=1280x720 pos=- source=settings`，`inner=1920x1080`。
  - 第 1 組（3.000、3.120）：`[ui] window toggle maximize`，接著 `[ui] window save screen=browse state=normal size=1280x720 pos=-`。
  - 第 2 組（6.000、6.120）：`[ui] window toggle maximize`，接著 `[ui] window save screen=browse state=maximized size=1280x720 pos=-`。
- 結果：兩次雙擊都切換。回到 normal 時大小是 1280x720，和最大化前相同。通過。

判定：驗收 2 通過（R2 與 R3 的每次雙擊都有 `window toggle maximize`）。

## 驗收 3：REQ-UX-101 (2) 與 (5) 的其他項目（issue 實測第 3 點）

REQ-UX-101 (2) 雙擊與還原：

- 雙擊空白處切到 maximized，再雙擊切回 normal，大小相同。見驗收 2 的 R3。通過。
- R5 的第 1 步也是雙擊，把 R3 留下的 maximized 還原成 normal：`2.120 window toggle maximize`，`window save ... state=normal size=1280x720 pos=-`。

REQ-UX-101 (5) 分頁、搜尋框、設定檔按鈕（R5）：

- 指令：`env NFVIEW_UI_LAYOUT=1 NFVIEW_UI_SCRIPT='2:tap=750,40;2.12:tap=750,40;4:press=150,40;4.1:move=170,40;4.2:release=170,40;5:tap=150,40;5.12:tap=150,40;7:press=949,40;7.1:move=969,40;7.2:release=969,40;8:tap=949,40;8.12:tap=949,40;10:press=750,40;10.1:move=770,40;10.2:release=770,40;11:press=1038,40;11.1:move=1058,40;11.2:release=1058,40;12:tap=1038,40;12.12:tap=1038,40;14:shot=<work>/r5-elements.png;16:close'`
- 觀察，依步驟：
  - 分頁 `shows`（150, 40）拖 20 px（4.000 至 4.200）：沒有 `window move start`。
  - 分頁 `shows` 雙擊（5.001、5.124）：沒有 `window toggle maximize`。`nav=shows via=click` 2 行（5.040、5.174），分頁照常切換。
  - 搜尋框（949, 40）拖 20 px（7.000 至 7.200）：沒有 `window move start`。
  - 搜尋框雙擊（8.001、8.124）：沒有 `window toggle maximize`。`nav=search via=click` 2 行（8.041、8.174），`page=search open`，照常開啟搜尋頁。
  - 設定檔按鈕（1038, 40）拖 20 px（11.000 至 11.200）：沒有 `window move start`。
  - 設定檔按鈕雙擊（12.000、12.120）：沒有 `window toggle maximize`。`nav=profile via=click` 1 行（12.042），設定檔選單照常開啟。
  - 正向對照：導覽列空白處（750, 40）拖 20 px（10.000 至 10.200）：有 `[ui] window move start`。這表示這個環境的拖曳有作用，前面三項沒有 log 不是因為拖曳沒有送出。
- 結果：分頁、搜尋框、設定檔按鈕的拖曳與雙擊，都沒有 `window move start` 與 `window toggle maximize`。三者的點擊行為照舊。通過。

判定：驗收 3 的 REQ-UX-101 (2) 與 (5) 通過。其他項目見「未執行的條件」。

## 截圖（只存檔，不判斷版面）

- r1-profile-dblclick.png（R1）
- r1b-profile-dblclick-home.png（R1b）
- r2-bar-empty-dblclick.png（R2）
- r3-bar-empty-dblclick-x2.png（R3）
- r5-elements.png（R5）
