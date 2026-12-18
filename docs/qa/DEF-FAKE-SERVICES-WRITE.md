# qa 報告：DEF-FAKE-SERVICES-WRITE

- **Issue：** #307（PR #310）
- **合併 commit：** `8363677`。執行檔：用 `git archive` 取出後 build（main `6b6647a` 的 `src` 和它相同）。
- **日期：** 2026-12-17
- **方式：** REQ-CLI-063 驗收 (1)～(6)。暫時的 `HOME`，`XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME` 都在它下面。主 tree 的 `tools/headless.sh`，`OMNIPLAY_NO_AUDIO=1`。只用假資料與 Sintel。沒有碰真實的 `~/.config/omniplay/` 等目錄。
- **準備：** 一般位置放 2 個檔：
  - `services.json`：記住設定檔 B（`FAKEPRF-B2`）。用另 1 個暫時目錄的 `browse --fake` 選 #2 產生。
  - `settings.json`：`{"muted":false,"sub_twterms":false,"volume":30}`。
  - 權限 600，修改時間 2026-01-01 00:00:00。sha256 前 12 碼：`services.json` `6e05a14dfc0d`，`settings.json` `2b38df0d4397`。

## 結果：PASS

每一步之後，一般位置的 2 個檔 sha256 與修改時間都不變。`fake/` 以外只有這 2 個檔：`$XDG_DATA_HOME/omniplay/cdm`、`$XDG_CACHE_HOME/omniplay/catalog`、`$XDG_CACHE_HOME/omniplay/posters` 都沒有檔。每次 stderr 都有 `[fake] state dir=$T/.config/omniplay/fake cdm=$T/.local/share/omniplay/fake/cdm cache=$T/.cache/omniplay/fake`。

| 驗收 | 步驟 | 結果 |
|---|---|---|
| (1) | `browse --fake`：選 #1，開 81034，播放，下鍵 3 次，開面板切換，按 `M`，結束 | `switched #1`，`remembered in services.json`。`volume restored=100`（沒有讀一般位置的 30），`volume saved=70 muted=false`，`volume saved=70 muted=true`。新檔只在 `fake/`：`fake/services.json`、`fake/settings.json`、`fake/catalog/{netflix,disney}/<雜湊>/home.json`、`fake/posters/` 25 個 |
| (1) `--cache-dir` | 加 `--cache-dir $T/cd` | 海報 24 個在 `$T/cd` |
| (2) | 重新啟動，開同一部播放 | `profile service=netflix remembered #1`，沒有選單，沒有用 B。`volume restored=70 muted=true`（上一步的值） |
| (3) | 刪除 `fake/` 後啟動 | `not chosen yet: menu`。選 #1 後播放：`volume restored=100 muted=false` |
| (4) | `play --fake`，下鍵 3 次，`M` | `volume restored=100`，`volume saved=70`，`saved=70 muted=true` |
| (5) Netflix | `NFVIEW_FAKE_AUTH_EXPIRED=netflix`，按 `L` 開重新登入畫面。第 9 秒 `touch` 一般位置的 `netflix/cookies.json`，第 15 秒 `touch` `fake/netflix/cookies.json` | `relogin open`，`relogin watch every_s=2`。第 9～15 秒沒有 `relogin check`。`t=16.041 relogin check via=mtime`，`relogin ok` |
| (5) Disney+ | 同上，`disney/login.json` | 同上：`t=16.039 relogin check via=mtime`，`relogin ok`。一般位置的檔沒有引起檢查 |
| (6) | `test-play 20 --subs zh-TW.vtt --sub-lang zh-TW`，下鍵 3 次，面板切換台灣用語，`M` | `volume restored=100`，`subs twterms on`，`volume saved=70`，`twterms switch off via=menu-key`，`subs twterms off`。`fake/settings.json` 是 `muted` true、`sub_twterms` false、`volume` 70，權限 600 |
| log | 9 次執行 | 結束碼都是 0。`panic` 0 行 |

- (1) 的台灣用語：假資料的片播 Sintel，字幕沒有正體中文，所以台灣用語不能切換。面板的按鍵把字幕換成了另 1 個語言。台灣用語的寫入在 (6) 驗證。
- (5) 的 2 個登入資料檔是 qa 建立的空檔，只用來改修改時間。

## 原始資料

- qa scratchpad 的 `fakew/run.sh` 與各次的 log（本機，沒有 commit）。

## v0.5.0-rc.1 重測

- **版本：** v0.5.0-rc.1（`0121c5a4`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `af6eb69ae0a11b30`）
- **判定：** PASS
- **日期：** 2026-12-17 23:44～23:48
- **執行環境：** REQ-CLI-063 驗收 (1)～(6)。1 個暫時的 `HOME`（`$T`），3 個 XDG 變數都在它下面，9 次執行共用。主 tree 的 `tools/headless.sh`。`OMNIPLAY_NO_AUDIO=1`。假資料 `tests/fixtures/browse`（取自 `0121c5a4`）與 Sintel。負載 load average 12～47（16 核）。
- **準備：** 一般位置放 4 個檔，權限 600，修改時間 2026-01-01 00:00:00：
  - `services.json`：記住設定檔 B（`FAKEPRF-B2`），用另 1 個暫時目錄的 `browse --fake` 選 #2 產生。sha256 前 12 碼 `6e05a14dfc0d`。
  - `settings.json`：`{"muted":false,"sub_twterms":false,"volume":30}`，`2b38df0d4397`。
  - `netflix/cookies.json`、`disney/login.json`：空檔，只給 (5) 改修改時間。

每一步之後，`services.json` 與 `settings.json` 的 sha256 與修改時間都不變。`fake/` 以外只有準備的 4 個檔：`$XDG_DATA_HOME/omniplay/cdm`、`$XDG_CACHE_HOME/omniplay/catalog`、`$XDG_CACHE_HOME/omniplay/posters` 都沒有檔。每次 stderr 都有 `[fake] state dir=$T/.config/omniplay/fake cdm=$T/.local/share/omniplay/fake/cdm cache=$T/.cache/omniplay/fake`。

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| (1) `browse --fake`：選 #1，開 81034，播放，下鍵 3 次，面板，`M` | PASS | `not chosen yet: menu`，`switched #1`，`remembered in services.json`。`play request id=95034003 title=81034`。`volume restored=100 muted=false`（沒有讀一般位置的 30），`volume saved=70 muted=false`，`volume saved=70 muted=true`。新檔只在 `fake/`：`fake/services.json`（`FAKEPRF-A1`）、`fake/settings.json`（`{"muted":true,"volume":70}`，權限 600）、`fake/catalog/{netflix,disney}/<雜湊>/home.json`、`fake/posters/` 25 個 |
| (1) `--cache-dir` | PASS | 加 `--cache-dir $T/cd`：海報 24 個在 `$T/cd` |
| (2) 重新啟動 | PASS | `profile service=netflix remembered #1`，沒有選單，沒有用 B。播放：`volume restored=70 muted=true`（上一步的值） |
| (3) 刪除 `fake/` 後啟動 | PASS | `not chosen yet: menu`。選 #1 後播放：`volume restored=100 muted=false` |
| (4) `play --fake` | PASS | `volume restored=100`，下鍵 3 次 `volume saved=70 muted=false`，`M` 後 `volume saved=70 muted=true` |
| (5) Netflix | PASS | `NFVIEW_FAKE_AUTH_EXPIRED=netflix`，按 `L`：`t=4.000 relogin open service=netflix`，`relogin watch service=netflix every_s=2`。第 9 秒 `touch` 一般位置的 `netflix/cookies.json`，第 15 秒 `touch` `fake/netflix/cookies.json`。第 9～15 秒沒有 `relogin check`。`t=16.001 relogin check service=netflix via=mtime`，`t=16.503 relogin ok service=netflix` |
| (5) Disney+ | PASS | 同上，`disney/login.json`：`t=16.037 relogin check service=disney via=mtime`，`t=16.045 relogin ok service=disney`。一般位置的檔沒有引起檢查 |
| (6) `test-play 20` | PASS | 先刪 `fake/settings.json`。`--subs zh-TW.vtt --sub-lang zh-TW`，下鍵 3 次，面板切換台灣用語，`M`：`volume restored=100`，`subs twterms on`，`volume saved=70 muted=false`，`twterms switch off via=menu-key`，`volume saved=70 muted=true`。`fake/settings.json` 是 `{"muted":true,"sub_twterms":false,"volume":70}`，權限 600 |
| 單元測試 | PASS | 引用 rc 的 `cargo test`（`docs/releases/v0.5.0-rc.1.log`）：`userenv::tests::fake_mode_paths ... ok`、`userenv::tests::normal_mode_paths_unchanged ... ok`、`commands::tests::fake_mode_commands ... ok` |
| log | PASS | 9 次執行（加 (6) 的第 1 次），結束碼都是 0。`panic` 0 行 |

- (1) 的台灣用語：假資料的片播 Sintel，字幕沒有正體中文（面板 `twterms=disabled`）。面板的按鍵把字幕換成 `nl`。台灣用語的寫入在 (6) 驗證。
- (6) 的第 1 次沿用 (4) 的 `volume 70 muted=true`，下鍵 3 次後是 40。改成先刪 `fake/settings.json` 重做，表中是第 2 次。2 次的一般位置的檔都不變。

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
