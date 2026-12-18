# qa 報告：TD-NF-FINISH-WAIT

- **Issue：** #260
- **說明：** 合併時沒有 qa 報告。本檔從 v0.5.0-rc.1 的 rc 重測開始。

## v0.5.0-rc.1 重測

- **版本：** v0.5.0-rc.1（`0121c5a4`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `af6eb69ae0a11b30`）
- **判定：** PASS（不用帳號的範圍，帳號實測另記）
- **日期：** 2026-12-17 23:40～23:42
- **執行環境：** 每次新的暫時 HOME 與 XDG_*，主 tree 的 tools/headless.sh，`OMNIPLAY_NO_AUDIO=1`。`NFVIEW_FAKE_PROGRESS_DELAY_MS=1000`，假資料 rc 的 `tests/fixtures/browse` 拿掉 `profiles.json`，Netflix 分區播公開測試內容 Sintel。負載（loadavg 1 分鐘）41.66～24.15

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| 1 `end()` 不等，`wait_sent()` 等到送完 | PASS | 引用 rc 的 `cargo test`（`docs/releases/v0.5.0-rc.1.log`）：`events::tests::end_does_not_wait_wait_sent_does ... ok`、`events::tests::wait_returns_in_3_s_when_sender_is_stuck ... ok`、`playreport::tests::replay_then_wait_sent_sends_both_sessions ... ok` |
| 2 按 `Q` 到畫面關閉（事件延遲 1000 ms，送出端合計 2 秒） | PASS | 3 次，第 1 個 `Q`：6 ms（`t=12.000` 到 `t=12.006`）、7 ms（`t=12.000` 到 `t=12.007`）、11 ms（`t=12.001` 到 `t=12.012`）。第 2 個 `Q`：7、37、10 ms。都是 `report_ms=0`。PR 的改前是 2010～2012 ms |
| 2 下一次播放前等上一次的事件 | PASS | 3 次的 `[events] finish: waited` 是 1000、1000、1001 ms，之後才 `play start`（`t=14.501`、`14.500`、`14.484`） |
| 3 `stop` 在 `license released` 之後、下一次 `start` 之前 | PASS | 3 次都是 `play end … license released` → `[events] engage` → `[events] stop` → 下一次 `[events] start`。第 2 次播放的 `stop` 在 `t=25.000 quit via=Q` 之前 |
| 程式結束 | PASS | 3 次都是 `quit via=Q`、`[events] finish: waited 0 ms for the last events`、`exit=0`。`panic` 0 行 |
| 全部測試 | PASS | 引用 rc 的 `cargo test`（`docs/releases/v0.5.0-rc.1.log`）：lib `test result: ok. 811 passed; 0 failed; 4 ignored`，`omniplay` 執行檔 `24 passed; 0 failed` |

指令：

```
NFVIEW_FAKE_PROGRESS_DELAY_MS=1000 \
NFVIEW_UI_SCRIPT='2:key=enter;4:key=enter;12:key=q;13:key=enter;21:key=q;25:key=q' \
  tools/headless.sh ~/.local/bin/omniplay-rc browse --fake <fixture 拿掉 profiles.json>
```

- 片子 id 是 `95034003`（PR 時是 `95034000`）。rc 的 fixture 和 PR 時不同，第 4 秒的 `Enter` 開的是另一張卡片。不影響判定。

### 帳號實測，qa 另做

- Netflix 真實播放：要 Netflix 帳號與 lead 發的租約。判定照 issue #260 review N1：`stop` 在程式結束前、而且在下一次 `start` 之前出現。`stop` 在 release 之前不算失敗。

## v0.5.0-rc.2

- **版本：** v0.5.0-rc.2（`a5726faa`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `06c2093d36dfa860`）
- **判定：** 引用 v0.5.0-rc.1 的結果（上一節）。
- **日期：** 2026-12-18
- **理由：** rc.1 到 rc.2 只多 1 個 commit `a5726faa`（DEF-NAVBAR-HIGHLIGHT）。它只改 `src/browse.rs`（1 行）與 `src/browse_home.rs`（詳細頁的導覽列反白）。本任務的驗收不含導覽列反白，所以沒有重跑。
- **rc.2 的 `cargo test`：** `docs/releases/v0.5.0-rc.2.log`，lib `812 passed; 0 failed; 4 ignored`，`omniplay` 執行檔 24 passed。

### 帳號實測（2026-12-18，租約 NF-ACCT-1218）

- **執行檔：** `~/.local/bin/omniplay-rc`（v0.5.0-rc.2，sha256 開頭 `06c2093d36dfa860`）。
- **播放：** 18:28～18:30，1 次。`tools/nflease.py run -- tools/headless.sh omniplay-rc browse`，聲音送到 `headless.sh` 的無聲裝置 `nfnull`。設 `NFVIEW_AUDIO_STATS=1` 與 `NFVIEW_UI_LAYOUT=1`。
- **腳本：** 搜尋「愛情怎麼翻譯」，開詳細頁（`page=details open id=81697769`），按 `Enter` 播放接著看的集：第 9 集 `81697783`，從 bookmark 95 秒開始。第 38 秒用面板把音軌換成英語。第 47.5 秒點進度列的 92% 位置，讓片尾倒數自動換到第 10 集 `81697784`。第 10 集播約 60 秒後按 `Q`。
- **license：** `license ok` 2 次，2 集都有 `license released`（`release_ms` 338 與 479）。E123 0 行，`panic` 0 行。
- **第 1 次（18:20）不算數：** 設了 `OMNIPLAY_NO_AUDIO=1`，程式略過換音軌（`audio track=英語 via=menu ignored (no audio)`）。點進度列的座標是舊版面的位置，沒有換集。license 有釋放。
- **判定：** PASS（issue #260 review N1：`stop` 在程式結束前，而且在下一次 `start` 之前）。

| 項目 | 判定 | 證據 |
|---|---|---|
| 換集時 | PASS | 第 9 集：`license released`，`[events] stop position=3670 ok`，`finish: waited 192 ms for the last events`。之後第 10 集才有 `[events] start position=11 ok` |
| 程式結束時 | PASS | 第 10 集：`[events] stop position=67 ok`，`play end id=81697784 via=Q license released`，`finish: waited 0 ms for the last events`。結束碼 0 |

## v0.5.0-rc.3

- **版本：** v0.5.0-rc.3（`d5867fa3`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `d65df4a29211b955`）
- **判定：** 引用上一節 v0.5.0-rc.2 的結果。
- **日期：** 2026-12-18
- **理由：** rc.2 到 rc.3 只多 1 個 commit `d5867fa3`（DEF-BACK-SHRINK）。它只改 `src/ui.rs`（視窗最大化時不拖動）與 `docs/usage.md`（1 行）。照 `handoff/RC-v0.5.0-pm.md` 第 12 節，沒有重跑。
- **rc.3 的 `cargo test`：** `docs/releases/v0.5.0-rc.3.log`，lib `813 passed; 0 failed; 4 ignored`，`omniplay` 執行檔 24 passed。
