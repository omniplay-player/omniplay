# DEF-CSD-BAR-DOUBLE：在設定檔按鈕上雙擊，視窗最大化

來源：#898 UX-CSD-TITLEBAR 的互動實測，`docs/qa/UX-CSD-TITLEBAR-qa.md` 第 5 節（main 60cf1780）。違反 REQ-UX-101 (e) 與驗收 (5)。

## 1. 現象

- 第 1 下：`nav=profile via=click`，開啟設定檔畫面。
- 第 2 下（0.12 s 後）：`[ui] window toggle maximize`，`state=maximized`。
- 「節目」分頁與搜尋的雙擊正常。

## 2. 根因

程式位置是 main 181f76de。

1. `chrome_bar`（`src/browse.rs:10598`）在每個畫面上方 80 的範圍放 1 個 `ui.interact` 區域。它在頁面之前畫，所以導覽列的項目蓋在它上面。
2. 雙擊用 egui 的 `Response::double_clicked()`。它的條件是「這個區域收下這一下」加上「全域的按下次數是 2」。
3. egui 0.38 的按下次數記在 `PointerState`（`input_state/mod.rs` 的 `click_count`），不分 widget。條件只有 2 個：和上一下相隔不到 0.3 s，位置相差不到 6。
4. 第 1 下由設定檔按鈕收下，開啟設定檔畫面。設定檔畫面沒有導覽列，同一個位置變成 `chrome_bar` 的空白處。
5. 第 2 下由 `chrome_bar` 收下。全域的按下次數是 2，所以 `double_clicked()` 是 true。`Chrome::bar_input`（`src/app_window.rs:220`）沒有檢查第 1 下在哪裡，直接回 `ToggleMaximize`。

「節目」與搜尋正常的原因：換頁後導覽列還在，第 2 下仍落在同一個項目上，`chrome_bar` 沒有收下這一下。

## 3. 其他導覽列項目

`nav()`（`src/browse.rs:10243`）的各項目換到的畫面如下。

| 項目 | 換到 | 換後導覽列 | 同樣的情形 |
|---|---|---|---|
| 設定檔 | 設定檔畫面 | 沒有 | 有（本缺陷） |
| 首頁、各頁面、YouTube、搜尋 | 選片的頁面 | 有 | 沒有 |
| 瀏覽 | 下拉選單 | 有 | 沒有 |
| 通知 | 通知清單 | 有 | 沒有 |
| 我的清單（未提供） | 提示文字 | 有 | 沒有 |

- 只有設定檔按鈕會換到沒有導覽列的畫面。設定、帳號、加入與移除服務的畫面都從設定檔畫面或按鍵開啟，不從導覽列開啟。
- 這些全螢幕畫面的按鈕都在畫面中間或下方，不在上方 80 的範圍內。所以反方向（在全螢幕畫面點按鈕回到選片畫面，第 2 下落在導覽列空白處）目前不會發生。
- 同一個原因的其他可能情形：點了項目後，版面移動，第 2 下落在空白處。例如詳細頁的返回鈕，回到首頁後導覽列少了返回鈕，項目往左移。也例如視窗在螢幕左上角時按最大化鈕，最大化後按鈕往右移。這 2 種沒有實測。第 4 節的修正也處理這 2 種。

## 4. 修正

規則：2 下都由導覽列的空白處收下，才算雙擊。第 1 下由項目收下時，第 2 下不算雙擊。

### 4.1 `src/app_window.rs`

1. `BarFrame` 加 2 個欄位：
   - `clicked: bool`：空白處在這一格收下 1 下（`resp.clicked()`）。
   - `any_click: bool`：這一格在任何位置有 1 下主鍵的按一下。
2. `Chrome` 加 1 個欄位 `bar_clicked: bool`：上一下由空白處收下。
3. `bar_input` 的雙擊改成下面的寫法。先判斷，再更新 `bar_clicked`：

```rust
let pair = f.double_clicked && self.bar_clicked;
if f.any_click {
    self.bar_clicked = f.clicked;
}
```

4. `!self.client()` 或 `f.gone` 時，`bar_clicked` 設成 false。
5. 回傳 `ToggleMaximize` 的條件從 `f.double_clicked` 改成 `pair`。

### 4.2 `src/browse.rs` 的 `chrome_bar`

在 `BarFrame` 填入 2 個新欄位：

- `clicked`：`resp.clicked()`。
- `any_click`：`i.pointer.any_click()`。

不改 `chrome_bar` 的範圍，也不改設計文件第 3 節。沒有導覽列的畫面，上方空白處照舊可以拖曳與雙擊。

### 4.3 不採用的做法

- 換畫面時清掉按下次數：只處理設定檔按鈕。第 3 節的版面移動不換畫面，仍會發生。
- 改 egui 的 `max_double_click_delay`：所有地方的雙擊都受影響，也沒有解決原因。

## 5. 測試

### 5.1 `app_window.rs` 的單元測試

1. 第 1 格 `any_click`，`clicked` 是 false。第 2 格 `any_click`、`clicked`、`double_clicked` 都是 true：回 None。
2. 2 格的 `clicked` 都是 true，第 2 格 `double_clicked` 是 true：回 `ToggleMaximize`。
3. 第 1 格 `clicked`，再 1 格 `gone`，再 1 格 `double_clicked`：回 None。
4. `system_title_bar_no_bar_actions` 最後 1 行要先送 1 格 `clicked`，再送 `double_clicked`，才回 `ToggleMaximize`。

### 5.2 `browse.rs` 的測試

用 `page_ui` 跑完整的一格。在設定檔按鈕上送 2 下，相隔 0.12 s。

- 設定檔畫面開啟。
- 輸出沒有 `Maximized` 指令。
- 同樣的步驟在導覽列空白處送 2 下：有 1 個 `Maximized(true)`。

`top_bar_moves_and_maximizes_the_window` 照舊通過。

## 6. 驗收

照 qa 的重現方式：`tools/headless.sh` 開 `browse --fake tests/fixtures/browse`，用暫時的 HOME 與 XDG 目錄，設 `NFVIEW_UI_LAYOUT=1`。

1. 在設定檔按鈕上送 2 個 `tap`，相隔 0.12 s：log 有 `nav=profile via=click`，沒有 `window toggle maximize`。
2. 在導覽列空白處雙擊：log 有 `window toggle maximize` 與 `state=maximized`。
3. 再做 1 次 REQ-UX-101 驗收 (2) 與 (5) 的其他項目：結果和 qa 第 5 節相同。

## 7. 分類

- 只改 UI 的輸入判斷。不碰 CDM、license、登入、身分與租約，不屬於高風險 8 項。
- 主要檔案：`src/app_window.rs`、`src/browse.rs`（只改 `chrome_bar` 與測試）。
- 不需要 Netflix 實測。
