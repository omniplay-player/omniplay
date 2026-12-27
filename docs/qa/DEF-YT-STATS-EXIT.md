# qa：DEF-YT-STATS-EXIT（#983，PR #984）

- 日期：2026-12-27
- 版本：
  - 功能檢查用 main 60cf1780 的 release build。
  - 時間比較用合併 commit d22f28a3 與它的前一個 commit beb57dc0。2 個都是 release build，用 `git archive` 取出再 build。
- 方法：用 `tools/headless.sh` 開 `omniplay browse`，用真的帳號，設 `NFVIEW_UI_LAYOUT=1`。用 `NFVIEW_UI_SCRIPT` 搜尋 aqz-KE-bpKQ，播放第 1 個結果。這個結果是 TkmI8e21vOc，沒有廣告。判斷依據是 log，畫面不截圖。
- 帳號在這部影片的觀看位置因此改變。

## 1. 按 `Q`、`Backspace` 後送最後的 `watchtime`（main 60cf1780）

每次都播約 60 s 再結束播放。

| 情況 | 結束播放 | 之後的 log | 按鍵到 `play end` |
|---|---|---|---|
| `Q` | `back via=Q`，`play end ... via=Q` | `stats sent .../watchtime`，`stats: waited 0 ms for the last reports` | 10 ms |
| `Backspace` | `back via=Backspace`，`play end ... via=Backspace` | `stats sent .../watchtime`，`stats: waited 1 ms for the last reports` | 9 ms |
| 全螢幕 | `F` 後是 `overlay fullscreen=true via=F`。`Esc` 後是 `overlay fullscreen=false via=Esc`。之後按 `Q` | `stats sent .../watchtime`，`stats: waited 0 ms for the last reports` | 10 ms |

- 3 次的畫格都是 dropped 0。結束碼都是 0。
- 判定：通過。

## 2. 和修正前比較回到選片畫面的時間

- 修正前後的 UI 是播放頁，不是展開卡。所以用同時期的 2 個 commit 比較，不用 main。
- 2 版交替各跑 3 次。每次播約 60 s 後按 `Q`。
- 時間的算法：log 的 `script key=q` 到 `play end ... via=Q`，2 個值用同一個時鐘。

| 版本 | 第 1 次 | 第 2 次 | 第 3 次 | `back via=Q` 之後的 `watchtime` |
|---|---|---|---|---|
| 修正前 beb57dc0 | 22 ms | 24 ms | 11 ms | 0 次（3 次都沒有） |
| 修正後 d22f28a3 | 11 ms | 11 ms | 12 ms | 1 次（3 次都有） |

- 修正後的時間沒有變長。差異在 13 ms 以內，條件是 200 ms 以內。
- 修正前，按 `Q` 之後沒有送 `watchtime`。修正後，每次都送 1 個。
- 判定：通過。

## 3. 按 `Q` 後立刻關閉視窗（main 60cf1780）

- 操作：播放約 54 s 後按 `Q`。0.3 s 後點導覽列右端的關閉按鈕（`close@1820,18,40,44`）。
- log：
  - `back via=Q` 之後馬上有 `stats sent .../watchtime`。
  - `play end ... via=Q`，`player overlay close via=q`。
  - `nav=close via=click`，接著是 `stats: waited 0 ms for the last reports`。
- 程式在點關閉後約 0.1 s 內結束，結束碼 0。條件是 3 s 內結束。
- 判定：通過。

## 4. `yt-play aqz-KE-bpKQ 30`（main 60cf1780）

- log：`30 s deadline: stop`，之後有 `stats sent .../watchtime`。
- 畫格：shown=1749，dropped=7（0.40%），29.79 s。
- 結束碼 0。
- 判定：通過。

## 5. 決定 222 播放檢查（main 60cf1780）

結果見 `docs/qa/v0.25.0.md` 第 1 節。已登入與未登入的結束碼都是 0，畫格 1153 與 1157。判定：通過。

## 結論

5 項都通過。

## 記錄規則

- log 寫檔前已過濾。只記路徑、影片 id、數字。
- 沒有記 cookie、token、`visitorData` 與 URL 參數值。沒有截圖。
