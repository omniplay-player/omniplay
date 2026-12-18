# qa 報告：PLAY-VOLUME-REMEMBER 驗收 4（帳號實測）

- **Issue：** #301（PR #304）
- **合併 commit：** `bd5e42a`。執行檔：main `fb1184d` 的 release build，用 `git archive` 取出後 build，30950656 bytes（和 platform 報告的大小相同）。
- **日期：** 2026-12-17
- **方式：** Netflix 與 Disney+ 租約（lead 發）。`nflease.py run [--service disney] -- tools/headless.sh <執行檔> play <id>`，設 `OMNIPLAY_NO_AUDIO=1`。每次約 15 秒，用 `NFVIEW_UI_SCRIPT` 按鍵後按 `q`。用真實的設定目錄，qa 沒有讀 `settings.json`，只看 log 的 `[ui] volume` 行。

## 結果：PASS

| 順序 | 服務 | log | 判讀 |
|---|---|---|---|
| 1（18:31） | Netflix 81697783 | `warning: saved volume not used (no saved volume); default used`，`volume restored=100 muted=false`。下鍵 2 次：`volume=90%`、`volume=80%`。`volume saved=80 muted=false` | 原本沒有存過音量（V0 = 預設 100） |
| 2（18:32） | Disney+（DEF-DSN-MULTIMAP 的那一集） | `volume restored=80 muted=false`。上鍵 1 次：`volume=90%`。`volume saved=90 muted=false` | Netflix 改的音量，Disney+ 沿用 |
| 3（18:37） | Netflix 81697783 | `volume restored=90 muted=false`。上鍵 1 次：`volume=100%`。`volume saved=100 muted=false` | Disney+ 改的音量，Netflix 沿用 |

- license：Netflix 2 次都是 `license ok` 1 行、`license released` 1 行。Disney+ 有 `[disney] license 674 bytes` 與 `license released`。沒有 E123、Quota、LEASE WARN。log 沒有 `panic`。
- 結束時音量是 100，不靜音，和開始時的預設值相同。`settings.json` 現在多了 `volume` 與 `muted` 2 個鍵，值等於預設值。
- 第 3 次在第 1 次結束 334 秒後開始（Netflix 的 300 秒間隔）。

## 原始資料

- qa scratchpad 的 `card/n1.log`、`card/d1.log`、`card/n2.log`（過濾後），本機，沒有 commit。

## v0.5.0-rc.1 重測

- **版本：** v0.5.0-rc.1（`0121c5a4`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `af6eb69ae0a11b30`）
- **判定：** PASS（不用帳號的範圍，帳號實測另記）
- **日期：** 2026-12-17 23:41～23:43
- **執行環境：** REQ-PLAY-034 的 `test-play 20` 驗收。暫時的 `HOME` 與 `XDG_*`，(1)～(3)、(5)～(7) 共用 1 個，(4) 另用 1 個。設定檔是 `$XDG_CONFIG_HOME/omniplay/fake/settings.json`。主 tree 的 `tools/headless.sh`。`NFVIEW_AUDIO_STATS=1`，不設 `OMNIPLAY_NO_AUDIO`（聲音送到 nfnull）。Sintel。負載 load average 12～47（16 核）。
- **帳號實測，qa 另做：** 驗收 4（Netflix 與 Disney+ 之間沿用音量）。

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| (1) 沒有存過 | PASS | `warning: saved volume not used (no saved volume); default used`，`volume restored=100 muted=false`，`gain=1.00` |
| (2) 下鍵 3 次 | PASS | `volume=90%`、`80%`、`70% ... via=down`，`volume saved=70 muted=false`。檔案權限 600，內容 `{"muted":false,"volume":70}` |
| (2) 下次播放 | PASS | `volume restored=70 muted=false`，`t=0.000 volume=70% muted=false output=70% via=restore`，`[audio] stats ... gain=0.70 track=en` |
| (3) 靜音 | PASS | `volume=70% muted=true output=0% via=M`，`volume saved=70 muted=true`。下次播放 `volume restored=70 muted=true`，`gain=0.00`。按 `M`：`volume=70% muted=false output=70% via=M`，`volume saved=70 muted=false` |
| (4) 拖動滑桿 | PASS | `drag=427,668,-73,0`（`[ui] layout` 的 `volume=318,658..428,678`）。滑桿 10 行，`97%` 到 `30% ... via=slider`。`volume saved` 只有 1 行：`volume saved=30 muted=false`。檔案 `{"muted":false,"volume":30}`，權限 600 |
| (5) 值超出範圍 | PASS | `volume` 改成 150：`warning: saved volume not used (volume 150 is not 0 to 100); default used`，`volume restored=100 muted=false`，播放正常，結束碼 0 |
| (5) 型別錯誤 | PASS | `volume` 改成 `"abc"`：`warning: saved volume not used (volume: not an integer); default used`，`volume restored=100 muted=false`。警告沒有檔案內容 |
| (6) 其他鍵保留 | PASS | 檔案有 `sub_twterms:false` 與巢狀 `other`，下鍵 1 次：`volume saved=40 muted=false`。之後的檔案 `{"muted":false,"other":{"a":[1,2]},"sub_twterms":false,"volume":40}` |
| 離開時補存 | PASS | `3:key=down;3.1:key=q`：`t=3.101 quit via=Q` 之後 `volume saved=30 muted=false` |
| 單元測試 | PASS | 引用 rc 的 `cargo test`（`docs/releases/v0.5.0-rc.1.log`）：`settings::tests::settings_int_round_trip_and_types ... ok`、`settings::tests::settings_saved_volume_defaults ... ok` |
| log | PASS | 11 次執行，結束碼都是 0。`panic` 0 行 |

- 第 1 次拖動用 platform 報告的座標 `drag=1067,695,-73,0`，沒有碰到滑桿（這次視窗是 1280x720），音量不變。改用 `[ui] layout` 的座標重做。第 2 次 `-77` 停在 26%，`volume saved=26` 也只有 1 行。表中是第 3 次 `-73` 的結果。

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
- **判定：** Netflix 部分 PASS。驗收 4 的「Netflix 與 Disney+ 之間沿用」待 Disney+ 租約。

| 項目 | 判定 | 證據 |
|---|---|---|
| 開始時讀回音量 | PASS | `volume restored=100 muted=false`，`volume=100% ... via=restore` |
| 調整與儲存 | PASS | 下鍵 2 次：`volume=90%`、`80%`，`volume saved=80`。上鍵 2 次：`90%`、`100%`，`volume saved=100`。結束時是 100，和開始前相同 |

## v0.5.0-rc.3

- **版本：** v0.5.0-rc.3（`d5867fa3`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `d65df4a29211b955`）
- **判定：** 引用上一節 v0.5.0-rc.2 的結果。
- **日期：** 2026-12-18
- **理由：** rc.2 到 rc.3 只多 1 個 commit `d5867fa3`（DEF-BACK-SHRINK）。它只改 `src/ui.rs`（視窗最大化時不拖動）與 `docs/usage.md`（1 行）。照 `handoff/RC-v0.5.0-pm.md` 第 12 節，沒有重跑。
- **rc.3 的 `cargo test`：** `docs/releases/v0.5.0-rc.3.log`，lib `813 passed; 0 failed; 4 ignored`，`omniplay` 執行檔 24 passed。
