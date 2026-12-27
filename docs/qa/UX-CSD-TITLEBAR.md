# UX-CSD-TITLEBAR 驗收（#898，qa-p）

**qa-p：** PASS

- 版本：omniplay 0.24.0 (3fdce1f5)
- 日期：2026-12-27
- 結論：實機做的條件都通過。驗收 1～4 是單元測試，這次不能執行，列在未執行。全螢幕的 F、Q 行為、3 個視窗按鈕的功能與鍵盤焦點、最大化切換都通過。F1（全螢幕時焦點留在視窗按鈕）已修正。
- 未執行的條件：驗收 1～4（單元測試，cargo test 不在可執行清單）；`decorations=server` 的情境；導覽列空白處的拖曳與雙擊；Esc 行為；全螢幕的邊緣調整大小；Netflix 失效列的文字；yt-play；需要帳號或使用者桌面互動的條件（未執行，要互動的 qa）。詳見下方「未執行」。

## 驗收 1～4（單元測試）

- 指令：無。cargo test 不在可執行清單內。
- 觀察：未執行。
- 結果：未執行（要 cargo test）。

## 驗收 5（截圖：沒有系統標題列，導覽列右端有 3 個按鈕）

- 指令：`tools/headless.sh env NFVIEW_UI_LAYOUT=1 NFVIEW_UI_SCRIPT='2:key=enter;5:shot=<work>/a.png;8:key=q' ./target/release/omniplay browse --fake tests/fixtures/browse`
- 觀察：
  - log：`[ui] window decorations=client platform=wayland`。
  - log：`[ui] layout window-buttons focus=- items=minimize@1100,18,40,44 maximize@1146,18,40,44 close@1192,18,40,44`。
  - `shot saved ... 1280x720`。a.png 只有 app 的畫面，沒有系統標題列。導覽列右端有 3 個按鈕。
  - `quit via=Q`。
- 結果：通過。

## 全螢幕（REQ-UX-101 (h)，lead 定案）

- 指令：`tools/headless.sh env NFVIEW_UI_LAYOUT=1 NFVIEW_UI_SCRIPT='2:key=enter;4:key=f;6:shot=<work>/b.png;8:key=q' ./target/release/omniplay browse --fake tests/fixtures/browse`
- 觀察：
  - log：`fullscreen on via=F`。導覽列的項目是 `back`、`home`、…、`notify`、`search`、`profile`，沒有 `minimize`、`maximize`、`close`。
  - b.png 是 `1920x1080`。導覽列照畫，沒有 3 個視窗按鈕。
  - 全螢幕時按 `Q`：`quit via=Q`。
  - 全螢幕時按 `Alt+F4`：`quit via=Alt+F4`（另一次 run）。
- 結果：通過。

## 視窗按鈕：點擊與最大化

- 指令：`tools/headless.sh env NFVIEW_UI_LAYOUT=1 NFVIEW_UI_SCRIPT='2:key=f;4:tap=1166,40;6:shot=<work>/d.png;8:key=q' ./target/release/omniplay browse --fake tests/fixtures/browse`（起始為全螢幕，第 1 個 `F` 回到視窗）。
- 觀察：
  - `nav=maximize via=click`。
  - `window save screen=browse state=maximized size=1280x720`。
  - 最大化後按鈕換成：`minimize@1728,18,40,44 restore@1774,18,40,44 close@1820,18,40,44`。
  - d.png 是 `1920x1080`。
  - `quit via=Q`。
- 結果：最大化與按鈕換成還原：通過。雙擊與拖曳未執行（見下）。

## 鍵盤焦點與全螢幕的 F1（review #900）

- 指令：`tools/headless.sh env NFVIEW_UI_LAYOUT=1 NFVIEW_UI_SCRIPT='2:key=arrowup;2.3:key=arrowup;2.6:key=arrowright;2.8:key=arrowright;3:key=arrowright;3.2:key=arrowright;3.4:key=arrowright;3.6:key=arrowright;3.8:key=arrowright;4:key=arrowright;4.2:key=arrowright;4.4:key=arrowright;4.6:key=arrowright;4.8:key=arrowright;5.2:key=f;5.6:key=enter;6.5:shot=<work>/h.png;8:key=alt+f4' ./target/release/omniplay browse --fake tests/fixtures/browse`（起始為視窗模式）。
- 觀察：
  - 視窗模式：焦點從導覽列的 `home` 右移 12 次，依序到 `profile`、`minimize`、`maximize`、`close`。log：`window-buttons focus=minimize`、`focus=maximize`、`focus=close`。
  - 按 `F` 進入全螢幕後，焦點移到 `profile`（log：`focus=1769,18,91,44`），`window-buttons focus=-`。
  - 按 `Enter`：`nav=profile via=enter`，開啟設定檔選單。沒有 `Close`，視窗沒有結束。
  - `quit via=Alt+F4` 是最後的收尾。
- 結果：通過。F1 已修正。

## F、Q 在搜尋框（lead 定案：輸入框有焦點時不作用在視窗）

- 指令：`tools/headless.sh env NFVIEW_UI_LAYOUT=1 NFVIEW_UI_SCRIPT='2:key=slash;2.5:key=a;3:key=f;3.5:key=q;5:shot=<work>/i.png;7:key=alt+f4' ./target/release/omniplay browse --fake tests/fixtures/browse`
- 觀察：
  - `page=search open`。
  - 按 `f` 與 `q` 之後沒有 `fullscreen on/off` 與 `quit` 的 log。視窗動作沒有發生。
  - i.png 的輸入框是空的，沒有出現 `a`、`f`、`q`。harness 的 `key=` 送出的字沒有進入搜尋框，所以打字行為無法確認。
- 結果：通過（F、Q 沒有作用在視窗）。打字行為未確認。

## 未執行

- 驗收 1～4（單元測試）：cargo test 不在可執行清單。
- `decorations=server` 的情境（視窗管理器畫系統標題列）：沒有執行，只能用單元測試。
- 拖曳導覽列的空白處（6 個邏輯像素）：`drag=` 在 browse 腳本回 `bad item`。docs/usage.md 只把 `drag=` 列在播放畫面的操作。
- 雙擊導覽列空白處：腳本沒有雙擊動作，未執行。
- Esc 行為（lead 定案：不變）：未執行。
- 全螢幕時的邊緣調整大小與最大化時不能調整大小：未執行。
- Netflix 失效列的文字（3 步）：#898 的驗收條件沒有這一項，未執行。
- yt-play：不在 #898 的驗收條件內，未執行。
- 退出碼：包在 `tools/headless.sh` 內，沒有取得 Alt+F4 的退出碼，無法確認是否為 0。
- 需要帳號、登入、使用者桌面互動的條件：未執行（要互動的 qa）。Windows 實機也不在本次範圍。

## 觀察（非驗收條件）

- 視窗狀態會跨次保留。同一個暫存 HOME 內，上一次的 state（fullscreen、maximized）會在下次起動時還原（log：`window restore ... source=settings`）。測試前要先看 restore 那一行的 state，再決定按鍵順序。
- 鍵名：`/` 回 `unknown key /`，要寫 `slash`。
- 搜尋框無法用 `key=` 輸入文字，見上。
