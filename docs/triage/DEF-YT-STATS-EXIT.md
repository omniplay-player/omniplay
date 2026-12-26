# DEF-YT-STATS-EXIT：選片畫面離開 YouTube 播放時沒有送統計

triage，2026-12-26。來源：pm `pm-triage-stats-exit.md`、lead `lead-951-qa.md` 第 2 節與補充、qa `docs/qa/Y-ADS-MIDROLL-BROWSE.md` 第 2 項。這次只讀程式與 log，沒有送請求。

## 結論

- 是沒送，不是送了沒記。
  - 每個統計請求都經過 `youtube_play.rs` 的 `send_stat`。成功記 `stats sent <網址>`，失敗記 `stats failed <網址>: <原因>`，沒有不記 log 的路徑。
  - log 沒有這 2 行，表示離開後沒有任何統計請求。
- 根因在統計模組：`StatsReporter` 沒有「使用者停止」這個情況。
  - `urls()` 只在 3 種情況產生 `watchtime`：狀態改變（暫停、繼續、跳轉）、到了定時送的時間、`ended`（播到結尾）。
  - 按 `Q`、`Backspace` 離開時，最後 1 個 snapshot 還是 `playing`，沒有新的狀態，所以沒有產生 `watchtime`。
  - 接著 engine 結束，`EngineEnd::drop` 呼叫 `StatsReporter::close()`。`close()` 只關掉佇列，不放結束的 `watchtime`。
  - 最後 `PlayEnd` 呼叫 `Video::finish()`，`finish_within` 等佇列送完。佇列是空的，所以立刻結束，什麼都沒送。
- `yt-play` 時間到結束時也沒送。
  - 本機的 v0.23.0 log（`yt-play TvNYRR_Q-ow 30`，未登入）：`stats/playback` 1 次、`stats/watchtime` 3 次，接著 `30 s deadline: stop`、`engine finished via=exit`。之後沒有 `stats sent`。
  - 原因相同：`yt_play.rs` 最後呼叫 `reporter.finish()`，只等佇列，佇列是空的。
- 全螢幕時的 `Esc`：照 REQ-YT-121，`Esc` 只退出全螢幕，不離開播放。離開仍是 `Q` 或 `Backspace`，所以結果和上面相同。
- 只有播到結尾時會送：`ended` 的 snapshot 產生 `state=ended` 加 `final=1` 的 `watchtime`。

## 現在的等待（離開會不會變慢）

- `browse.rs` 的 `end_play` 在 UI 執行緒執行。順序是 `finish_engine`，然後 `drop(ads)`。`drop(ads)` 觸發 `PlayEnd`，`Video::finish` 在 UI 執行緒等統計與廣告回報，上限 `FINISH_WAIT` 3 s（`youtube_play.rs`）。
- 現在佇列通常是空的，所以這個等待幾乎是 0。修正後佇列多了 1 個結束的 `watchtime`。如果還在 UI 執行緒等待，每次離開都要等待這個請求，最多 3 s。
- Disney+ 已經有不擋 UI 的寫法，可以照用：
  - `disney_play.rs` 的 `ENDED`（每次結束播放時登記的完成通知）與 `wait_sent()`，上限 `FINISH_WAIT` 3 s。
  - `src/bin/omniplay/commands/browse.rs` 在 2 個時間點呼叫 `wait_sent()`：下一次播放開始前（`wait_then_open`，在開始播放的工作執行緒），以及程式結束前（`browse::run` 之後）。

## 修正交接單（交 lead，副本給 pm）

### 修正的位置

| 檔案 | 改什麼 | 和 #976 的關係 |
|---|---|---|
| `src/youtube_play.rs` | `StatsReporter` 記最後的位置；`close()` 先放結束的 `watchtime` 再關佇列；新增 `ENDED` 與 `wait_sent()` | 不衝突 |
| `src/youtube_open.rs` | `Video::finish()` 不在呼叫的執行緒等，改成登記到 `ENDED` | 不衝突 |
| `src/bin/omniplay/commands/browse.rs` | 程式結束前與 `wait_then_open` 加呼叫 `youtube_play::wait_sent()`；YouTube 的 opener 也包 `wait_then_open` | 不衝突，這不是 `src/browse.rs` |
| `src/bin/omniplay/commands/yt_play.rs` | 不用改：`reporter.finish()` 會等到結束的 `watchtime` 送出，上限 3 s | 不衝突 |

不用改 `src/browse.rs` 與 `src/ui.rs`，所以不用等 #976。lead 決定 #976 合併前或後開工。

### 1. 結束的 `watchtime`（`youtube_play.rs`）

- `Reporting` 加 1 個欄位：最後 1 個 snapshot 的位置與狀態。`urls()` 每次都更新它。
- `close()` 在關掉佇列前，條件成立時放 1 個 `watchtime`：
  - 條件：已經開始（`started`），還沒結束（`!finished`），不在片中廣告的空檔（`resume` 是 None）。
  - 參數照 `Stats::watchtime_url`：`cmt` 與 `et` 是最後的位置，`st` 是上次回報的位置，`state` 是最後的狀態（`playing` 或 `paused`），不加 `final=1`。
  - 放完後設 `finished = true`，同一次播放只送 1 次。
- 網頁版在使用者關閉分頁或離開影片時，送的 `state` 與有沒有 `final` [待觀察]。lead 決定先用上面的寫法，或先派 qa 觀察。
- `EngineEnd::drop` 在片中廣告的空檔不呼叫 `close()`，所以片中廣告的切換不會送結束的 `watchtime`。

### 2. 不擋離開（`youtube_open.rs`、`youtube_play.rs`）

- `youtube_play.rs` 新增 `static ENDED`（統計執行緒的完成通知）與 `pub fn wait_sent()`，寫法照 `disney_play::wait_sent`。
  - 上限：所有已結束的播放合計 `FINISH_WAIT` 3 s。
  - 超過上限時記 1 行，例如 `[youtube_play] stats: last reports not sent within 3 s`。之後再記 1 行 `waited <ms> ms`。
  - 沒有已結束的播放時立刻回來，不記 log。
- `Video::finish()` 改成：`reporter.close()`，把完成通知登記到 `ENDED`，廣告回報照樣。不在 UI 執行緒等待。
  - `media.close_all()` 的時間點不變。
  - 廣告回報 `run.finish_within` 要不要一起改成登記，由 lead 決定。現在它也在 UI 執行緒等待，上限是同一個 3 s。
- 程式結束時：`commands/browse.rs` 在 `disney_play::wait_sent()` 旁邊加 `youtube_play::wait_sent()`，最多再等 3 s。
- 下一次播放開始前：YouTube 的 opener 包 `wait_then_open`，在開始播放的工作執行緒等待，不在 UI 執行緒。
- 離開播放回到選片畫面時，UI 執行緒不等統計。

### 3. 測試（`cargo test`，假的 HTTP 與假時鐘）

- 播 20 s 後 `close()`：多 1 個 `watchtime`，`cmt` 是最後的位置，`state=playing`，沒有 `final`。
- 暫停後 `close()`：結束的 `watchtime` 是 `state=paused`。
- 播到結尾（`ended`）後 `close()`：沒有第 2 個結束的 `watchtime`。
- 第 1 個畫格前 `close()`：不送。
- 片中廣告的空檔（`resume` 不是 None）：不送。
- `wait_sent()`：假的 HTTP 延遲 10 s 時，3 s 內回來，log 有「not sent within」那 1 行。
- `Video::finish()` 不等：假的 HTTP 延遲 2 s 時，`finish()` 在 100 ms 內回來。

### 4. 驗收（qa，YouTube 不用租約）

- 選片畫面播 1 部沒有廣告的影片 60 s，按 `Q`：log 有 `back via=Q` 之後的 `stats sent https://s.youtube.com/api/stats/watchtime`。從 `back via=Q` 到回到選片畫面的時間，和修正前相差 200 ms 以內。
- 用 `Backspace` 重做 1 次，結果相同。全螢幕時先按 `Esc` 退出全螢幕，再按 `Q`，結果相同。
- 播放中按 `Q` 後立刻關閉視窗：程式結束前有 `stats sent`，或有「not sent within 3 s」那 1 行。程式在 3 s 內結束。
- `yt-play <id> 30`：`30 s deadline: stop` 之後有 `stats sent …/watchtime`，結束碼 0。
- 播到結尾：只有 1 個 `final=1` 的 `watchtime`。log 不印查詢字串，只看筆數。
