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
