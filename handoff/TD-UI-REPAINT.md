**Task ID:** TD-UI-REPAINT
**Assignee:** swe-10
**Worktree:** /home/foxdie/Projects/netflix-linux-poc/wt/TD-UI-REPAINT-swe-10/netflix-linux-poc（分支 TD-UI-REPAINT）
**基底:** main（含 G5-FIX）。目標 v0.2.0。review PASS 後等 v0.1.0 切線才合併。
**Background:** G5 實測：控制列顯示時 CPU 34.2%，隱藏（全螢幕）時 27.2%。每張影片畫面都會跑一次完整的 egui pass，控制列的版面配置與文字排版每秒做 24 次。G7 的 Netflix 播放可能更接近 REQ-PLAY-101 的 40% 上限。本任務先量出這 7 個百分點花在哪裡，再降低。另外處理 G5-FIX review 的建議 1～3（`NFVIEW_UI_SCRIPT` 的邊界情況、字幕清單執行緒結束沒有 log）。

**設計決定（lead）:**
1. 先量測，再改。用 `perf record -g`（或 `perf top -p`）比較控制列顯示與隱藏時的熱點，在 Reply 區列出前 10 個函式與比例。
2. 改法由你依量測結果選，在 Reply 區寫出理由。可考慮的方向（不限於此）：
   - 控制列的內容（時間文字、圖示）只在秒數或狀態改變時重新排版，其餘畫面重用上次的 shapes 或 galley。
   - 影片畫面更新時只重畫影片的 paint callback，不重跑整個 UI（如果 eframe 0.38 做得到）。
   - 降低控制列的繪製成本（例如減少半透明疊層、圓角、文字數量）。
3. 不可以改變任何行為與 log 格式（G5 的驗收依賴這些 log）。
4. G5-FIX review 建議：
   - 建議 1：`NFVIEW_UI_SCRIPT` 的秒數用 `Duration::try_from_secs_f64`，上限 86400 s，超過時印 `[ui] NFVIEW_UI_SCRIPT: bad item ...`。
   - 建議 2：沒有 `:` 的項目也印 `bad item`。
   - 建議 3：`subs-list` 執行緒沒有送出清單就結束時，印 `[ui] subtitles: track list thread ended without a list`，並 `request_repaint`。

**Scope:**
- `src/ui.rs`
- `src/video_out.rs`（只在改法需要時）

**Acceptance Criteria:**
1. 量測（同一台機器、同一個指令、各量 60 秒）：
   - 控制列顯示：`/home/foxdie/Projects/netflix-linux-poc/netflix-linux-poc/tools/headless.sh ./target/release/nfview test-play 100 --subs tests/fixtures/subs/zh-Hant.vtt`，開播 8 秒後 `tools/measure.sh '^\./target/release/nfview test-play' 60`。
   - 控制列隱藏：同上加 `NFVIEW_UI_SCRIPT="3.0:key=f"`，log 出現 `bar hidden` 後量。
   - 改前（main）與改後各量一次。貼出 4 次輸出。
   - 目標：改後「顯示」與「隱藏」的 `cpu_avg` 差距 ≤ 3 個百分點，或「顯示」的 `cpu_avg` 比改前少 4 個百分點以上。PSS 不增加超過 5 MiB。
   - 機器負載會影響數字。量測時記下 `uptime` 的 load average；load 高於 4 時等一下再量。
2. 行為回歸：`NFVIEW_UI_SCRIPT="2.0:key=space;4.0:key=space;5.0:key=arrowdown;6.0:key=m;7.0:key=m;8.0:menu=subs;8.5:sub=en;10.0:key=f;13.0:key=escape;15.0:key=q"`，log 中每個動作的結果和改前相同。同步統計：丟棄 < 1%、p95 < 50 ms、`nonmono=0`。
3. 建議 1～3：`NFVIEW_UI_SCRIPT="1e30:key=q;x;3.0:key=q"` 印 2 行 `bad item`，3 秒時結束，結束碼 0，不 panic。加單元測試。
4. `cargo test` 全部通過；`cargo clippy --lib --bin nfview` 本任務改的檔案沒有新警告。

**測試規則:** 開視窗的指令一律加 `tools/headless.sh` 前綴（主 tree 的絕對路徑）。可以用 `NF_HEADLESS=nfswe10` 開自己的無頭實例，測完用同一個名稱 `--stop`；不要停共用的 `nftest`。禁止 `xdotool`、`ydotool`、`/dev/uinput`、KWin script。不截圖。

**Steps:**
1. Read /home/foxdie/Projects/netflix-linux-poc/netflix-linux-poc/AGENTS.md，照規則做。
2. Read `src/ui.rs`、`src/video_out.rs`、`handoff/G5.md` 與 `handoff/G5-FIX.md` 的 Reply（log 格式、`NFVIEW_UI_SCRIPT` 語法）、`handoff/G5-FIX-review.md`（建議 1～3）。
3. 先 build main 的版本，量改前數字與 perf 熱點。
4. 實作，執行驗收條件 1～4，輸出貼到 Reply 區。
5. commit：`git commit -m "TD-UI-REPAINT: <說明>" -- <自己改的檔案>`，在 Reply 區貼 `git log -1 --stat`。
6. 通知 lead：`herdr agent prompt w1A:p8 "TD-UI-REPAINT 完成，見 /home/foxdie/Projects/netflix-linux-poc/netflix-linux-poc/handoff/TD-UI-REPAINT.md"`。

**一行試播：** `cd /home/foxdie/Projects/netflix-linux-poc/wt/TD-UI-REPAINT-swe-10/netflix-linux-poc && /home/foxdie/Projects/netflix-linux-poc/netflix-linux-poc/tools/headless.sh ./target/release/nfview test-play 30`

## Reply
