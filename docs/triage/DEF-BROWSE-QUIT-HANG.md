# DEF-BROWSE-QUIT-HANG：browse 按 q 後停在 stopping

triage，2026-12-26。來源：lead 交接單 `def-browse-quit-hang.md`，qa 的 log `pc-54045310/qb.log`、`yt22/an1.log`。

## 結論

- 這不是結束時卡住。2 次的 `q` 都不是結束鍵，視窗照設計留在選片畫面。
- `[browse] stopping` 不是 `q` 印的。它是 `tools/headless.sh` 到上限時送 SIGTERM，Ctrl-C 處理函式印的。
- 收到 SIGTERM 後程式正常結束。結束碼 124 是 `headless.sh` 回報逾時用的，不是 omniplay 的結束碼。
- 程式不用改。要改的是 qa 的 UI 腳本，見「建議」。

## 證據

### `[browse] stopping` 的來源

- 這行只在 `src/browse.rs` 的 `interrupt::install` 印出。條件是收到 SIGINT 或 SIGTERM，而且沒有播放中的 engine 與開始中的播放。
- `q` 結束時印的是 `[browse] t=<秒> quit via=Q`，或 `quit via=Q relogin=<服務>`、`quit via=Q youtube`。2 份 log 都沒有這幾行。
- `tools/headless.sh` 用 `timeout -k 15 <上限>` 執行程式。到上限時送 TERM，15 s 後才送 KILL。逾時的結束碼是 124。
- 2 份 log 在 `stopping` 之後都有 `interrupted; closing` 與 `interrupted`。這 2 行是程式自己結束時印的，所以程式在 KILL 之前已經結束。
- 時間對得上：
  - `qb.log`：browse 的 `t=215.031 interrupted`，上限 220 s。browse 比 `headless.sh` 晚約 5 s 開始。
  - `an1.log`：browse 的 `t=199.658 interrupted`，上限 200 s。

### 第 1 種：YouTube 播放中按 `q`

- log 依序是 `script key=q`、`[ui] back via=Q`、`play end … via=Q`、`window restore screen=browse`、`posters ready visible=10`。
- 播放中的 `Q` 是離開播放，回到開始播放前的畫面（REQ-BRW-024）。它不結束程式。
- 回到選片畫面後，腳本沒有再送按鍵。視窗等了約 131 s（`t=84.113` 到 `t=215.031`），直到 `headless.sh` 送 TERM。

### 第 2 種：Netflix 登入失效時按 `q`

- `t=60.000` 的 `escape` 已經關掉重新登入畫面（`relogin cancel service=netflix`）。`t=68.000` 按 `q` 時，重新登入畫面已經不在。
- 這時的畫面是搜尋頁，輸入欄有游標。qa 的截圖 `an1-home.png` 顯示搜尋頁，不是首頁。
- 搜尋頁的輸入欄有焦點時，`input` 不把 `Q` 當結束鍵（`src/browse.rs` 的 `!(page == PageKind::Search && field_focused)`）。`Q` 要能打進搜尋字（REQ-BRW-030）。
- `NFVIEW_UI_SCRIPT` 的 `key=q` 只送按鍵事件，不送文字事件，所以輸入欄也沒有多出 `q`。log 沒有新的 `search send`，畫面沒有變化。
- 重新登入畫面開著時，`Q` 會結束程式（REQ-MSV-041，`quit via=Q relogin=<服務>`）。這次按 `q` 時已經不是這個畫面。

### 重現（假資料，暫時 HOME，`tools/headless.sh`）

用 qa 的 84426f65 執行檔與 `browse --fake tests/fixtures/browse`。沒有送任何服務的請求，沒有播放。

| 腳本 | 結果 |
|---|---|
| `2:key=enter;4:key=slash;5:text=abc;7:key=q;9:shot=…;10:key=escape;12:key=q` | `t=7.000 script key=q` 之後沒有 `quit`，截圖是搜尋頁，輸入欄是 `abc`。`t=10` 的 `escape` 回到首頁（`page=home back top=0`）。`t=12.000 quit via=Q`，結束碼 0。 |
| `2:key=enter;4:key=slash;5:text=abc;7:key=q;8:term=0` | `t=8.001 script: SIGTERM sent`，接著 `[browse] stopping`、`t=8.010 interrupted; closing`、`interrupted`。收到 TERM 後 9 ms 結束，結束碼 130。 |

所以搜尋頁的 `q` 不結束程式，SIGTERM 會讓程式在 10 ms 內結束。這和 qa 的 2 份 log 相同。

## 交接單要求的對象

lead 列的 4 個對象都不是這次的原因：

- 播放的 engine 或 SABR 連線：`play end … release_ms=62` 已經結束，結束前沒有播放。
- `omniplay-ytbg`：收到 TERM 後程式自己結束，沒有等待輔助程序。
- relogin watch：`t=60.000` 已經取消。
- poster 的工作執行緒：`posters ready` 之後沒有等待。

這次沒有超過 5 s 的結束等待，所以不用加結束的時限。

## 建議（交 lead 判斷）

1. qa 的 UI 腳本：要結束程式時，先確認畫面是可以用 `q` 結束的畫面。
   - 播放中：送 2 次 `q`，中間間隔 3 s 以上。第 1 次離開播放，第 2 次結束程式。
   - 搜尋頁：先送 `escape` 回到首頁，再送 `q`。
   - 判斷結束是否正常，用 log 有沒有 `quit via=Q`。結束碼 124 加 `[browse] stopping`，表示 `q` 沒有結束程式，程式到上限才收到 TERM。
2. 選做，程式的小改動，不急：Ctrl-C 處理函式的 `[browse] stopping` 加上 `t=<秒>`，和其他行相同。這樣 log 看得出它和 `q` 的時間差。這要 swe 改 `src/browse.rs`，由 lead 決定要不要派。
3. 使用者自己的 browse：真實鍵盤在搜尋欄按 `q` 時，`q` 打進搜尋字。播放中按 `q` 回到選片畫面。這 2 個都是需求的行為，不會讓使用者的 browse 停住。
