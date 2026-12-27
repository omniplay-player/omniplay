# qa：UX-CSD-TITLEBAR（#898，PR #900）互動實測與 qa-p 比對

- 日期：2026-12-27
- 版本：main 60cf1780 的 release build。這個 commit 包含合併 commit c9fe19db。
- 依據：pm `qa-898-pm.md` 與 `qa-898-add.md`。REQ-UX-100～102 的驗收欄。
- 方法：
  - 用 `tools/headless.sh` 開 `browse --fake tests/fixtures/browse`，設 `NFVIEW_UI_LAYOUT=1`。
  - 每次都用新的暫時 HOME、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME`。所以視窗每次都從 `state=normal size=1280x720` 開始。
  - 用 `NFVIEW_UI_SCRIPT` 送按鍵與滑鼠。拖曳用 `press`、`move`、`release`。雙擊用相隔 0.12 s 的 2 個 `tap`。
  - 結束碼是 `tools/headless.sh` 的結束碼，它就是 omniplay 的結束碼。
  - 截圖只放在暫存目錄，看完已刪除。
- 限制：
  - 設計文件第 119 行寫明，腳本的滑鼠動作只在程式內，視窗系統收不到。所以拖曳與調整大小只能看 `window move start`、`window resize start` 這 2 行 log。視窗不會真的移動或改大小。
  - 程式的截圖只有 app 自己畫的內容。系統標題列畫在 app 外面，截圖不會出現。所以「沒有系統標題列」的依據是 `decorations=client` 那行 log，不是截圖。

## 結論

- 通過的項目很多，有 1 項不通過：在設定檔按鈕上雙擊時，視窗切換成最大化（第 5 節）。
- 不能驗證：`decorations=server`、視窗系統的快捷鍵、真的移動或改大小、Windows。

## 1. 裝飾與視窗按鈕（REQ-UX-100）

| 項目 | 結果 |
|---|---|
| Wayland | `window decorations=client platform=wayland` |
| X11（`NF_HEADLESS_X11=1`） | `window decorations=client platform=x11`。空白處拖 20 px 有 `window move start` |
| 3 個按鈕 | `window-buttons ... minimize@1100,18,40,44 maximize@1146,18,40,44 close@1192,18,40,44` |
| 從選片畫面播 1 部假資料的片 | 播放時沒有新的 `decorations` 行，裝飾是整個視窗的設定。截圖是全黑，影片那層沒有截到 |
| `test-play 14` | 沒有 `decorations` 行，照現在的方式 |
| `decorations=server` | 無頭 KWin 支援用戶端裝飾，做不出這個情況。不能驗證，以 CI 的單元測試為準 |
| Meta 加上鍵 | 腳本的按鍵送不到視窗系統。不能驗證 |

## 2. 導覽列空白處的拖曳與雙擊（REQ-UX-101 (1)、(2)）

空白處是 YouTube 與通知之間（760,40）。

| 操作 | log | 判定 |
|---|---|---|
| 按下，移動 4 px 放開 | 沒有 `window move start` | 通過 |
| 按下，移動 10 px、20 px 放開 | 移到 10 px 時有 `window move start` | 通過 |
| 雙擊 | `window toggle maximize`，`window save screen=browse state=maximized size=1280x720` | 通過 |
| 再雙擊 | `window toggle maximize`，`window save screen=browse state=normal size=1280x720`，大小和之前相同 | 通過 |

## 3. 最小化、最大化、還原、關閉（REQ-UX-101 (3)、(4)、(6)，pm 補充的 3 項）

| 操作 | log | 判定 |
|---|---|---|
| 點最大化 | `nav=maximize via=click`，`state=maximized`。按鈕變成 `restore@1774,18,40,44` | 通過 |
| 最大化時點中間的按鈕（還原） | `nav=maximize via=click`，`state=normal size=1280x720`。按鈕變回 `maximize@1146` | 通過 |
| 點最小化 | `nav=minimize via=click`。之後腳本的動作都沒有執行，程式到 90 s 由 `headless.sh` 結束（124） | 通過，依據見下 |
| 鍵盤焦點到最小化，按 `Enter` | `window-buttons focus=minimize`，`nav=minimize via=enter`。之後同上，結束碼 124 | 通過，依據見下 |
| 鍵盤焦點到最大化，按 `Enter` | `nav=maximize via=enter`，`state=maximized`。焦點留在中間的按鈕，按鈕是 `restore` | 通過 |
| 再按 `Enter`（還原） | `nav=maximize via=enter`，`state=normal size=1280x720` | 通過 |
| 點關閉 | `nav=close via=click`，結束碼 0 | 通過 |
| 鍵盤焦點到關閉，按 `Enter` | `focus=minimize`、`focus=maximize`、`focus=close` 依序出現，`nav=close via=enter`，結束碼 0 | 通過 |
| `Alt+F4` | `quit via=Alt+F4`，結束碼 0 | 通過 |
| `Q` | `quit via=Q`，結束碼 0 | 通過 |
| 開啟後直接按 `Enter` | 第 1 個 `Enter` 選設定檔，第 2 個 `Enter` 開詳細頁。沒有結束 | 通過 |

- 最小化的依據：最小化的視窗不再重畫，所以之後的腳本動作（`Alt+F4`）沒有執行。用滑鼠點與按 `Enter`，2 次都這樣。程式沒有「已最小化」的 log。
- 截圖：最大化時右端的 3 個圖示是「—」「重疊的 2 個方框」「×」，是中性圖示。

## 4. 搜尋框有焦點時（REQ-UX-101 (4)、(7)）

- 腳本的 `key=` 只送按鍵，不送文字。所以照真的鍵盤，同一個時間送 `key=q` 與 `text=q`。

| 操作 | 結果 | 判定 |
|---|---|---|
| 按 `Q` | 沒有 `quit`，搜尋送出 `term_len=1` | 通過 |
| 按 `F` | 沒有 `fullscreen on`，截圖的搜尋框是「f」，視窗仍是 1280×720，3 個按鈕都在 | 通過 |

## 5. 在導覽列的項目上拖曳與雙擊（REQ-UX-101 (5)）

| 位置 | 拖 20 px | 雙擊 | 判定 |
|---|---|---|---|
| 「節目」分頁 | 沒有 `window move start` | 2 次 `nav=shows via=click`，沒有 `window toggle maximize` | 通過 |
| 搜尋 | 沒有 `window move start` | 2 次 `nav=search via=click`，沒有 `window toggle maximize` | 通過 |
| 設定檔按鈕 | 沒有 `window move start` | 第 1 下 `nav=profile via=click`，開啟設定檔畫面。第 2 下是 `window toggle maximize`，`state=maximized` | 不通過 |

- 原因的推測：設定檔畫面沒有導覽列。設計文件寫「沒有導覽列的畫面，最上方高 80 的空白處也可以拖曳與雙擊」。第 1 下開了設定檔畫面，第 2 下落在這個畫面的上方空白處，2 下合起來算成雙擊。
- 結果：使用者在設定檔按鈕上雙擊，視窗會最大化。REQ-UX-101 (5) 要求沒有 `window toggle maximize`。

## 6. 全螢幕（REQ-UX-101 (7)、(h)）

| 操作 | 結果 | 判定 |
|---|---|---|
| 按 `F` | `fullscreen on via=F`，`state=fullscreen`。截圖 1920×1080 有導覽列，沒有 3 個按鈕 | 通過 |
| 空白處拖 20 px、雙擊 | 沒有 `window move start` 與 `window toggle maximize` | 通過 |
| 開詳細頁再按 `Esc` | `page=details open`，`page=home back`。沒有 `fullscreen off`，截圖仍是 1920×1080 | 通過 |
| 再按 `F` | `fullscreen off via=F`，`state=normal`。3 個按鈕出現 | 通過 |
| 全螢幕時 `Alt+F4` | `quit via=Alt+F4`，結束碼 0 | 通過 |
| 全螢幕時 `Q` | `quit via=Q`，結束碼 0 | 通過 |

## 7. 最窄的視窗（REQ-UX-101 (4)）

- `OMNIPLAY_WINDOW_SIZE=1248x591`。按鈕是 `minimize@1080 maximize@1126 close@1172`。
- 開啟搜尋框：截圖的關閉鈕完整看得到。
- 開啟設定檔畫面：截圖右上角有 3 個按鈕，關閉鈕完整看得到。
- 判定：通過。

## 8. 邊緣調整大小（REQ-UX-102）

| 操作 | log | 判定 |
|---|---|---|
| 右邊緣（x=1277）往右拖 100 px | `window resize start edge=right` | 通過 |
| 右下角（1277,717） | `window resize start edge=bottom-right` | 通過 |
| 上邊緣、導覽列的位置（640,2） | `window resize start edge=top`，沒有 `window move start` | 通過 |
| 左邊緣（x=1） | `window resize start edge=left` | 通過 |
| 最大化時右邊緣（x=1917） | 沒有 `window resize start` | 通過 |

- `window save` 的寬度沒有變。原因是腳本的滑鼠動作送不到視窗系統（見開頭的限制）。寬度多 100 px 這點不能驗證。
- 另外看到：最大化時在上邊緣的導覽列（1000,2）往下拖，有 `window move start`。最大化時邊緣不作用，所以這裡算導覽列的拖曳。REQ 沒有規定最大化時的拖曳。

## 9. Netflix 失效列

- `NFVIEW_FAKE_AUTH_EXPIRED=netflix`。版面：`layout expired bars=netflix@48,96,1184,44,btn=1024,102,100,32`。
- 截圖：失效列在導覽列下面，文字是「Netflix 未登入。」與「要再登入一次，才能看訂閱與推薦。」，右邊是「重新登入」「稍後」。3 個視窗按鈕在導覽列，沒有和失效列重疊。
- 判定：通過。

## 10. 和 qa-p（haiku）結果的比對

qa-p 的報告是 `docs/qa/UX-CSD-TITLEBAR.md`（執行目錄 `UX-CSD-TITLEBAR-20261227-095946`），判定 PASS。

### 10.1 qa-p 寫通過的項目

| qa-p 的項目 | qa-p 的結果 | 我的結果 |
|---|---|---|
| 驗收 5：沒有系統標題列，右端有 3 個按鈕 | 通過 | 相同（log）。但截圖不能證明沒有系統標題列，見開頭的限制 |
| 全螢幕：有導覽列，沒有 3 個按鈕，`Q`、`Alt+F4` 結束 | 通過 | 相同 |
| 點最大化，按鈕換成還原 | 通過 | 相同 |
| 鍵盤焦點順序與 F1 | 通過 | 焦點順序相同 |
| 搜尋框的 `F`、`Q` 不作用在視窗 | 通過 | 相同 |

### 10.2 不一致與錯誤

1. 結論寫「3 個視窗按鈕的功能都通過」。但 log 只有 `nav=maximize via=click`（2 次）。最小化、還原、關閉都沒有測。這 3 項我在第 3 節補測，都通過。
2. 版本寫 `0.24.0 (3fdce1f5)`。這是主 tree 當時的執行檔，不是最新的 main。c9fe19db 在 3fdce1f5 之前，所以範圍內的程式有包含，結果仍然有效。
3. 寫「`drag=` 回 `bad item`，腳本沒有雙擊動作」，所以沒有測拖曳與雙擊。browse 的腳本有 `press`、`move`、`release`，2 個相近的 `tap` 就是雙擊。這 2 項可以測，我在第 2、5、6 節測了。
4. 寫「包在 `tools/headless.sh` 內，取不到結束碼」。`headless.sh` 會傳回 omniplay 的結束碼，我取得 0。
5. 寫「`key=` 送的字沒有進入搜尋框，打字行為無法確認」。腳本有 `text=`，可以送文字。我在第 4 節確認打字的行為。
6. 「未執行」列了 Netflix 失效列與 Esc。我在第 6、9 節補測，都通過。
7. 設定檔按鈕的雙擊問題（第 5 節）qa-p 沒有發現，原因是它沒有測雙擊。

## 記錄規則

- 只用假資料，沒有用帳號與租約。
- 截圖只放在暫存目錄，看完已刪除。
