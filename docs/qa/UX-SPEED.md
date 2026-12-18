# qa 報告：UX-SPEED

- **Issue：** #329（PR #330）
- **合併 commit：** `ae86b2b8`。執行檔：用 `git archive` 取出後 build，大小 31108640 bytes，和 platform 的報告相同。
- **日期：** 2026-12-17
- **方式：** REQ-UX-025，`test-play 64` 播 Sintel，依序用 1、0.5、0.75、1.25、1.5 倍，每種約 11 秒。只用按鍵（`S`、上下鍵、`Enter`），都在播放中換速。
  - 指令加主 tree 的 `tools/headless.sh`。用暫時的 `HOME` 與 3 個 XDG 變數，設 `NFVIEW_UI_LAYOUT=1` 與 `NFVIEW_AUDIO_STATS=1`。聲音送到 nfnull。
  - 低負載下執行（lead 在 #329 的要求）：`tools/lowload.sh --max 16 --hold 20`。結果 `load_start=14.10 load_end=13.30 load_max=14.31 lowload=1 waited=1140`。
  - 按鍵腳本：`13:key=s;13.4:key=arrowup;13.8:key=arrowup;14.6:key=enter;24.6:key=s;25.0:key=arrowdown;25.4:key=enter;35.4:key=s;35.8:key=arrowdown;36.2:key=arrowdown;36.6:key=enter;46.6:key=s;47.0:key=arrowdown;47.4:key=enter`

## 結果：PASS

| 項目 | 結果 |
|---|---|
| 速度和選擇相同 | `speed menu pick 0.5` → `[player] speed=0.5`，0.75、1.25、1.5 相同。選單開啟時標示 `current` 是目前的速度 |
| 同步誤差 | `p95\|err\|=14.6ms`，`max\|err\|=21.9ms`，小於 50 ms。`dropped=0 (0.00%)`，沒有 `video late` |
| 時間增加量 | 見下表，誤差都在 1.3% 以內，小於 5% |
| 換速時的空白 | 換速前後的 `[audio] stats` 都有聲音（`rms_src` -13.7 到 -35.8 dBFS），沒有低於 -60 dBFS 的秒 |
| log | 結束碼 0，`panic` 0 行 |

時間增加量。`pos` 是內容時間，`play` 是實際時間，取自相鄰 2 行 `[player] speed=`。1.5 倍取換速後的 `[audio] stats`（每 1 秒實際時間印 1 次，`t=` 是內容時間）：

| 速度 | 計算 | 結果 | 誤差 |
|---|---|---|---|
| 1 | 13.179 / 13.208 | 0.9978 | 0.2% |
| 0.5 | (18.652 − 13.179) / (24.017 − 13.208) = 5.473 / 10.809 | 0.5063 | 1.3% |
| 0.75 | (27.010 − 18.652) / (35.217 − 24.017) = 8.358 / 11.200 | 0.7463 | 0.5% |
| 1.25 | (40.411 − 27.010) / (46.008 − 35.217) = 13.401 / 10.791 | 1.2419 | 0.6% |
| 1.5 | `t=41.034` 到 `t=66.534`，17 個 1 秒間隔，每個都是 1.500 | 1.5000 | 0.0% |

- 0.5 倍期間，`[audio] stats` 的 `t=` 每秒增加 0.500。0.75 倍是 0.750，1.25 倍是 1.250，和速度相同。
- 音高不變與 1 倍不經過濾鏡（驗收 2、3）引用 platform 報告的單元測試與 regress，qa 沒有重做。

## 原始資料

- qa scratchpad 的 `spd/run.sh` 與 log（本機，沒有 commit）。

## v0.5.0-rc.1 重測

- **版本：** v0.5.0-rc.1（`0121c5a4`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `af6eb69ae0a11b30`）
- **判定：** PASS
- **日期：** 2026-12-17 23:49～23:51
- **執行環境：** 暫時的 HOME 與 XDG_*，主 tree 的 tools/headless.sh，`NFVIEW_UI_LAYOUT=1`。`NFVIEW_AUDIO_STATS=1`，聲音送到 nfnull。`test-play 64`（Sintel）。沒有做低負載量測（沒有拿 `nfperf.lock`）。load（1 分鐘值）開始 5.10，結束 7.02。
- **方法：** 照本報告的按鍵腳本，加截圖與最後的 `key=q`：`13:key=s;13.4:key=arrowup;13.8:key=arrowup;14.2:shot=speed-menu.png;14.6:key=enter;24.6:key=s;25.0:key=arrowdown;25.4:key=enter;35.4:key=s;35.8:key=arrowdown;36.2:key=arrowdown;36.6:key=enter;46.6:key=s;47.0:key=arrowdown;47.4:key=enter;70:key=q`

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| 速度和選擇相同 | PASS | `speed menu pick 0.5 via=menu-key` → `[player] speed=0.5 pos=13.162 play=13.191`。0.75 → `speed=0.75`，1.25 → `speed=1.25`，1.5 → `speed=1.5`。選單開啟時 `current` 是目前的速度（`(current 1)`、`(current 0.5)`、`(current 0.75)`、`(current 1.25)`） |
| 同步誤差（只記錄，負載見上） | PASS | `sync (pts - clock, after 1 s): n=1595 mean=-9.4ms p95\|err\|=14.7ms max\|err\|=31.4ms`，小於 50 ms。`frames: shown=1619 dropped=0 (0.00%)`，沒有 `video late` |
| 時間增加量 | PASS | 見下表，誤差都在 1.2% 以內，小於 5% |
| 換速時的空白 | PASS | 全部 65 行 `[audio] stats` 中，`t=` 大於 1 秒的行，`rms_src` 在 -40.2 到 -13.8 dBFS，沒有低於 -60 dBFS 的秒 |
| 截圖 | PASS | `speed-menu.png`：選單在速度按鈕上方，標題「播放速度」，5 項「0.5 倍」到「1.5 倍」。「1 倍」有勾號，「0.5 倍」反白。右邊的按鈕是音軌與字幕、播放速度、全螢幕 |
| 音高不變、1 倍不經過濾鏡 | PASS | 引用 rc 的 `cargo test`（`docs/releases/v0.5.0-rc.1.log`）：`atempo::tests::pitch_kept_length_scaled`、`normal_speed_passes_through`、`speed_change_processes_again_from_the_cut`、`audio::tests::respeed_cuts_the_queue_and_the_clock_does_not_jump`、`respeed_waits_for_a_switch`、`clock_runs_at_the_speed_of_the_samples` 都是 ok |
| log | PASS | 結束碼 0，`panic` 0 行 |

時間增加量。`pos` 是內容時間，`play` 是實際時間，取自相鄰 2 行 `[player] speed=`。1.5 倍取換速後的 `[audio] stats`（每 1 秒實際時間印 1 次，`t=` 是內容時間）：

| 速度 | 計算 | 結果 | 誤差 |
|---|---|---|---|
| 1 | 13.162 / 13.191 | 0.9978 | 0.2% |
| 0.5 | (18.633 − 13.162) / (24.000 − 13.191) = 5.471 / 10.809 | 0.5062 | 1.2% |
| 0.75 | (26.989 − 18.633) / (35.190 − 24.000) = 8.356 / 11.190 | 0.7467 | 0.4% |
| 1.25 | (40.414 − 26.989) / (45.990 − 35.190) = 13.425 / 10.800 | 1.2431 | 0.6% |
| 1.5 | `t=41.133` 到 `t=66.633`，17 個 1 秒間隔：1.501、1.499，其他 15 個都是 1.500 | 1.5000 | 0.0% |

- 0.5 倍期間，`[audio] stats` 的 `t=` 每秒增加 0.500（10 個間隔都是 0.500）。
- 截圖判讀後已刪除。

## v0.5.0-rc.2

- **版本：** v0.5.0-rc.2（`a5726faa`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `06c2093d36dfa860`）
- **判定：** 引用 v0.5.0-rc.1 的結果（上一節）。
- **日期：** 2026-12-18
- **理由：** rc.1 到 rc.2 只多 1 個 commit `a5726faa`（DEF-NAVBAR-HIGHLIGHT）。它只改 `src/browse.rs`（1 行）與 `src/browse_home.rs`（詳細頁的導覽列反白）。本任務的驗收不含導覽列反白，所以沒有重跑。
- **rc.2 的 `cargo test`：** `docs/releases/v0.5.0-rc.2.log`，lib `812 passed; 0 failed; 4 ignored`，`omniplay` 執行檔 24 passed。

## v0.5.0-rc.3

- **版本：** v0.5.0-rc.3（`d5867fa3`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `d65df4a29211b955`）
- **判定：** 引用上一節 v0.5.0-rc.2 的結果。
- **日期：** 2026-12-18
- **理由：** rc.2 到 rc.3 只多 1 個 commit `d5867fa3`（DEF-BACK-SHRINK）。它只改 `src/ui.rs`（視窗最大化時不拖動）與 `docs/usage.md`（1 行）。照 `handoff/RC-v0.5.0-pm.md` 第 12 節，沒有重跑。
- **rc.3 的 `cargo test`：** `docs/releases/v0.5.0-rc.3.log`，lib `813 passed; 0 failed; 4 ignored`，`omniplay` 執行檔 24 passed。
