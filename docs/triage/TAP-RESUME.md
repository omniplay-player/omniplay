# TAP-RESUME：暫停後再送 `tap=` 沒有恢復播放

triage，2026-12-16。來源：PR #249（UX-WINDRAG）review 備註 N3。

## 1. 結論

- 原因是播放器的測試腳本功能（`src/ui.rs` 的 `run_script`）有缺陷，不是腳本寫錯，也不是雙擊判定。
- `tap=` 只把滑鼠事件放進佇列 `self.inject`，沒有要求畫下一格。事件要等下一格的 `raw_input` 才送進 egui。
- 播放中每格都會重畫，所以第 1 次 `tap=` 正常。暫停後不重畫，佇列中的事件一直等到下一個腳本步驟才送出。
- 真的滑鼠不受影響。真的滑鼠事件由視窗系統送來，eframe 收到事件就畫下一格。這點由程式推論，無頭顯示上不能送真的滑鼠事件。
- 瀏覽視窗（`src/browse.rs` 3690 到 3695 行）的 `tap=` 已經在放進佇列後呼叫 `self.ctx.request_repaint()`，沒有這個缺陷。播放器少了這 1 行。

## 2. 實測

版本：main 63740a8，從 `git archive` 建置。內容：`test-play 20`（Sintel）。用主 tree 的 `tools/headless.sh`，暫時的 `HOME` 與 `XDG_*`。

| 次 | `NFVIEW_UI_SCRIPT` | 結果（`run.err`） |
|---|---|---|
| A | `5:tap=400,250;7:tap=400,250;10:key=q` | `t=5.254 pause via=click`。7 秒的 `tap=` 之後沒有 `play via=click`，到 `t=10.000 script key=q` 都是暫停 |
| B | A 加上 `7.5:move=400,250` | `t=7.500 script move=400,250`，之後 `t=7.700 play via=click pos=3.616s latency=180.2ms` |
| C | `5:tap=400,250;7:key=space;10:key=q` | `t=7.000 play via=space pos=3.595s latency=0.0ms` |

判讀：

- B：7 秒的 `tap=` 事件等到 7.5 秒的腳本步驟畫了 1 格，才開始送出。`tap=` 送出的 3 組事件（移動、按下、放開）每格送 1 組，再等雙擊判定的 180 ms，所以在 7.700 秒恢復。這證明事件只是沒有送出，按一下的處理正確。
- C：按鍵由 `run_script` 直接處理，不經佇列，所以立刻恢復。
- 雙擊判定只看 180 ms（`DOUBLE_CLICK`，`src/ui.rs` 44 行）。2 次 `tap=` 相隔 2 秒，不會判成雙擊。A 也沒有 `fullscreen` 的 log。

## 3. 修正交接單（交 lead 派工）

**Scope:** `src/ui.rs`

**Steps:**

1. 在 `run_script`（908 行起）的 `"move" | "tap"` 與 `"wheel"` 分支（937 到 944 行），把事件放進 `self.inject` 之後，呼叫 `self.ctx.request_repaint()`。寫法照 `src/browse.rs` 3692 到 3694 行，加同樣的註解。
2. 不改 `raw_input`（1202 行）。它在送出每組事件後已經要求重畫，所以第 2 組以後的事件不受影響。

**Acceptance Criteria:**

1. 在無頭顯示執行上表的 A。`run.err` 有 `play via=click`，時間在 7.0 到 7.5 秒之間（預期約 7.25 秒：3 格加 180 ms）。
2. C 的結果不變。
3. 播放中的 `tap=`：第 1 次 `pause via=click` 的時間和修正前相同（5.23 到 5.26 秒）。
4. `cargo test` 全部通過。

**一行試播：**

```
NFVIEW_UI_SCRIPT='5:tap=400,250;7:tap=400,250;10:key=q' tools/headless.sh ./target/release/omniplay test-play 20
```

## 4. 修正合併前的腳本寫法

- 暫停中要恢復播放，用 `key=space`。
- 一定要用 `tap=` 時，在它之後 0.1 秒加 1 個 `move=`，例如 `7:tap=400,250;7.1:move=400,250`。這個 `move=` 讓播放器畫 1 格，佇列中的事件就會送出。
