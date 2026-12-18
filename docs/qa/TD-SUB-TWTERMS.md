# qa 報告：TD-SUB-TWTERMS（test-play 驗收）

- **Issue：** #252（PR #255，合併 `e4d902a`）
- **執行檔：** main `8363677`（含 DEF-FAKE-SERVICES-WRITE）的 release build，用 `git archive` 取出後 build。
- **日期：** 2026-12-17
- **方式：** REQ-PLAY-059 驗收 (1)～(9)。`test-play` 讀寫 `$XDG_CONFIG_HOME/omniplay/fake/settings.json`（REQ-CLI-063），每項開始前刪除這個檔（第 7 項的 3 次除外，它們要沿用）。暫時的 `HOME`，3 個 XDG 變數都在它下面。主 tree 的 `tools/headless.sh`，`OMNIPLAY_NO_AUDIO=1`。指令：`test-play 20 --subs tests/fixtures/subs/twterms/zh-TW.vtt --sub-lang zh-TW`。字幕由程式內截圖判讀（Sintel 與測試字幕，只在 qa scratchpad，判讀後刪除）。
- **不在本報告：** Netflix 與 Disney+ 的正體中文字幕（帳號實測）。

## 結果：PASS

| 驗收 | 設定 | log | 畫面 |
|---|---|---|---|
| (1) | 不設參數 | `subs twterms on lang=zh-TW changed=9` | 「請安裝這個軟體」 |
| (2) | `--sub-twterms off` | `subs twterms off lang=zh-TW` | 「軟件」 |
| (3) | `OMNIPLAY_SUB_TWTERMS=0` | `subs twterms off` | 「軟件」 |
| (4) | `OMNIPLAY_SUB_TWTERMS=0` 加 `--sub-twterms on` | `subs twterms on ... changed=9` | 「軟體」 |
| (5) | `--sub-twterms abc` | `warning: --sub-twterms "abc": use on or off; the next setting is used`，接著 `twterms on` | 「軟體」 |
| (6) | 按 `A`，下方向鍵移到「台灣用語」，`Enter`；再 `Enter` 1 次 | `t=4.736 twterms switch off via=menu-key`，`t=6.509 twterms switch on via=menu-key`。字幕的讀取只在開始時（`t<1`），之後沒有新的字幕讀取 | 切換後 0.96 秒截圖是「軟件」，項目「台灣用語：關」，時間 0:03。第 2 次切換後 0.89 秒截圖是「軟體」，項目「開」，時間 0:04 |
| (7) | 切換成關閉後結束 | `fake/settings.json` 是 `{"sub_twterms":false}`，權限 600 | — |
| (7) | 不設參數重新執行 | `subs twterms off lang=zh-TW` | 「軟件」，面板項目「台灣用語：關」 |
| (7) | 設 `OMNIPLAY_SUB_TWTERMS=1` | `subs twterms on ... changed=9`。`settings.json` 不變 | 「軟體」 |
| (8) | `--subs en.vtt --sub-lang en`，在「台灣用語」按 `Enter` | `twterms switch ignored: subtitle not Traditional Chinese via=menu-key`。沒有寫 `settings.json` | 項目「台灣用語：開（停用）」 |
| (9) | `omniplay --help`、`docs/usage.md` | `--help` 有 `--sub-twterms <on|off> ... (env OMNIPLAY_SUB_TWTERMS=1|0; panel item 台灣用語; default on)`。`docs/usage.md` 5.2 節有參數、環境變數與面板的 3 個步驟 | — |
| log | 15 次執行 | 結束碼都是 0。`panic` 0 行 | — |

- 項目只用文字與中性色（面板截圖）。
- 第 7 項第 1 輪截圖在第 4 秒，畫面還沒有字幕（log 已有 `subtitles=zh-TW shown`）。這時第 1 個畫面還沒有出來。改在第 9 秒截圖重做，結果如上表。第 1～5 項在第 4 秒已有字幕，開始的時間每次不同。

## 原始資料

- qa scratchpad 的 `fakew/tw.sh` 與各次的 log（本機，沒有 commit）。截圖判讀後已刪除。

## v0.5.0-rc.1 重測

- **版本：** v0.5.0-rc.1（`0121c5a4`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `af6eb69ae0a11b30`）
- **判定：** PASS（不用帳號的範圍，帳號實測另記）
- **日期：** 2026-12-17 23:36～23:40
- **執行環境：** 每次新的暫時 `HOME` 與 `XDG_*`（第 6、7 項共用 1 個），主 tree 的 `tools/headless.sh`，`OMNIPLAY_NO_AUDIO=1`。指令 `test-play 20`（第 6 項 `test-play 30`）`--subs tests/fixtures/subs/twterms/zh-TW.vtt --sub-lang zh-TW`。字幕檔取自 `0121c5a4`。Sintel。負載 load average 35～62（16 核）。
- **帳號實測，qa 另做：** Netflix 與 Disney+ 的正體中文字幕。

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| (1) 不設參數 | PASS | `subs twterms on lang=zh-TW changed=9`。第 9 秒截圖「請安裝這個軟體」 |
| (2) `--sub-twterms off` | PASS | `subs twterms off lang=zh-TW`。截圖「軟件」 |
| (3) `OMNIPLAY_SUB_TWTERMS=0` | PASS | `subs twterms off lang=zh-TW`。截圖「軟件」 |
| (4) 環境變數 0 加 `--sub-twterms on` | PASS | `subs twterms on lang=zh-TW changed=9`。截圖「軟體」 |
| (5) `--sub-twterms abc` | PASS | `warning: --sub-twterms "abc": use on or off; the next setting is used`，接著 `subs twterms on lang=zh-TW changed=9`。截圖「軟體」 |
| (6) 面板切換 | PASS | `a`、下方向鍵、`Enter`：`t=7.001 twterms switch off via=menu-key`，`Esc` 關面板後截圖「軟件」，面板項目「台灣用語：關」。再切換：`t=12.003 twterms switch on via=menu-key`，截圖「軟體」，項目「開」。`subtitles=` 只有開始時的 2 行（`t=0.002`、`t=0.015`），沒有重新讀取字幕 |
| (7) 切換成關閉後結束 | PASS | `fake/settings.json` 是 `{"sub_twterms":false}`，權限 600 |
| (7) 不設參數重新執行 | PASS | `subs twterms off lang=zh-TW`。截圖「軟件」。開面板時 log `twterms=off` |
| (7) `OMNIPLAY_SUB_TWTERMS=1` | PASS | `subs twterms on lang=zh-TW changed=9`。截圖「軟體」。`settings.json` 仍是 `{"sub_twterms": false}` |
| (8) 英文字幕 | PASS | `--subs en.vtt --sub-lang en`，面板 log `twterms=disabled`。按 `Enter`：`twterms switch ignored: subtitle not Traditional Chinese via=menu-key`。`.config` 下沒有 `omniplay/`。截圖項目「台灣用語：開（停用）」 |
| (9) 說明 | PASS | `--help`：`--sub-twterms <on\|off>  Traditional Chinese subtitles: Taiwan terms on or off, any command (env OMNIPLAY_SUB_TWTERMS=1\|0; panel item 台灣用語; default on)`。`0121c5a4` 的 `docs/usage.md` 有「### 5.2 台灣用語」 |
| log | PASS | 11 次執行，結束碼都是 0。`panic` 0 行 |

- 面板開著時會蓋住字幕後半，所以第 6 項改成先按 `Esc` 關面板再截圖。

## v0.5.0-rc.2

- **版本：** v0.5.0-rc.2（`a5726faa`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `06c2093d36dfa860`）
- **判定：** 引用 v0.5.0-rc.1 的結果（上一節）。
- **日期：** 2026-12-18
- **理由：** rc.1 到 rc.2 只多 1 個 commit `a5726faa`（DEF-NAVBAR-HIGHLIGHT）。它只改 `src/browse.rs`（1 行）與 `src/browse_home.rs`（詳細頁的導覽列反白）。本任務的驗收不含導覽列反白，所以沒有重跑。
- **rc.2 的 `cargo test`：** `docs/releases/v0.5.0-rc.2.log`，lib `812 passed; 0 failed; 4 ignored`，`omniplay` 執行檔 24 passed。

### 帳號實測（2026-12-18，租約 NF-ACCT-1218）

- **執行檔：** `~/.local/bin/omniplay-rc`（v0.5.0-rc.2，sha256 開頭 `06c2093d36dfa860`）。
- **播放：** 18:35～18:37，1 次。`tools/nflease.py run -- tools/headless.sh omniplay-rc play 81205851`，設 `OMNIPLAY_NO_AUDIO=1`、`NFVIEW_SEEK_TRACE=1`、`NFVIEW_UI_LAYOUT=1`。
- **腳本：** `20:seek=600;35:seek=1200;50:seek=300;65:key=space;67:seek=900;72:key=space;80:key=a;82:wheel=990,400,-3000;84.5:wheel=990,400,3000;87:key=a;89:key=down;89.5:key=down;91:key=up;91.5:key=up;95:key=q`
- **license：** `license ok` 1 次，`license released` 1 次（`release_ms=433`）。E123 0 行，`panic` 0 行。
- **判定：** Netflix 的正體中文字幕 PASS。Disney+ 待 Disney+ 租約。

| 項目 | 判定 | 證據 |
|---|---|---|
| 預設選正體中文 | PASS | `subtitles: default zh-Hant found`，`subtitles=zh-Hant via=default` |
| 台灣用語轉換 | PASS | `[subs] subs twterms on lang=zh-Hant changed=2` |
| 面板的狀態 | PASS | `menu panel open ... subs: 關閉 zh-Hant zh-Hans en ja (current zh-Hant) twterms=on` |

## v0.5.0-rc.3

- **版本：** v0.5.0-rc.3（`d5867fa3`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `d65df4a29211b955`）
- **判定：** 引用上一節 v0.5.0-rc.2 的結果。
- **日期：** 2026-12-18
- **理由：** rc.2 到 rc.3 只多 1 個 commit `d5867fa3`（DEF-BACK-SHRINK）。它只改 `src/ui.rs`（視窗最大化時不拖動）與 `docs/usage.md`（1 行）。照 `handoff/RC-v0.5.0-pm.md` 第 12 節，沒有重跑。
- **rc.3 的 `cargo test`：** `docs/releases/v0.5.0-rc.3.log`，lib `813 passed; 0 failed; 4 ignored`，`omniplay` 執行檔 24 passed。
