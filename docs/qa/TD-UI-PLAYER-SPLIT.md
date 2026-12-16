# qa 報告：TD-UI-PLAYER-SPLIT

- **Issue／PR：** issue #149，PR #150（合併 commit `41bcc65`）
- **版本：** 改前 `d4feaf4`（合併 commit 的第 1 個 parent），改後 `41bcc65`。2 個版本都用 `git archive` 取出，在 scratchpad 各自 build 與 `cargo test`，之後刪除 target。不是 rc。
- **日期：** 2026-12-15 09:15～12:13
- **執行環境：** 每次都用暫時的 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME`，經主 tree 的 `tools/headless.sh`。只用 `--fake` 與 Sintel。
- **結論：** PASS（驗收 1～4）。

## 結果

| 條件 | 結果 | 證據 |
|---|---|---|
| 1 regress | PASS | 改前：`tools/regress.sh` 產生基準（`lowload=1`）。改後：`--base <改前的結果>`，`summary pass=16 diff=0`，`load_max=3.64 lowload=1`。第 1 次改後的結果是 `lowload=0`（`load_max=4.84`），不採用 |
| 1 `browse --fake` | PASS | 用 PR 的腳本：首頁、詳細頁、播放 1 集、開字幕選單選 `nl`、開音軌選單選 `en`、返回、搜尋 `sintel`。去掉時間欄位後，73 行中有 72 行相同。不同的 1 行是啟動時的海報計數，見說明 |
| 1 `test-play 20` | PASS | `[ui] layout` 行相同：`bar=0,656..1280,720 play=8,680..48,710 fullscreen=1202,680..1272,710 audio=1142,680..1194,710 subs=1034,680..1134,710 volume=908,685..1018,705 mute=860,680..900,710`。`[ui]` 行 12 行，差異 0 |
| 2 截圖 | PASS | `test-play 30`，暫停在 60 秒。視窗模式開字幕選單（1280x720）：AE 0。全螢幕開音軌選單（1920x1080）：AE 0。這次執行的 `[ui]` 行 32 行，差異 0 |
| 3 行數 | PASS | `src/ui.rs` 2554 行 → 2192 行，減少 362 行。`src/player_bar.rs` 273 行，`src/player_menu.rs` 134 行。`git diff --stat`：4 個檔案，445 行新增，398 行刪除（`lib.rs` 2 行） |
| 4 `cargo test` | PASS | 改前與改後都是 `319 passed; 0 failed; 1 ignored`。clippy 依 platform 的結果：exit 0 |

## 說明

- browse log 不同的 1 行：啟動 0.5 秒時的 `posters loading visible=20`。改前 `loading=20`，改後 `loading=19`。這一行在播放器出現前，和本任務改的程式無關。改後的版本再跑 3 次，3 次都是 `loading=20`。qa 判定是海報快取的時序差異。
- qa 另外在 browse 播放中截 2 張圖（字幕選單、音軌選單）。全圖的 AE 不是 0（9.7%、2.2%），原因是 2 個版本截圖時的影片位置差 1 秒（1:05 與 1:04）。不受影片影響的區域都相同：返回按鈕列（1280x56）AE 0，音軌選單 AE 0，控制列右側按鈕區 AE 0。字幕選單框的範圍內有 25 個像素不同，在選單框邊緣的影片部分。選單項目、選擇結果的 log 行相同。
- 驗收 2 的逐像素比較用 `test-play 30` 暫停時的畫面，結果 AE 0。

## 原始資料

- 記錄：scratchpad 的 `ps.log`、`ps/*.log`、`ps/*.norm`、`ps/regress-*.txt`、`dl.log`、`dl/regress-split.*`、`dl/poster-*.log`。
- 截圖（不進 repo）：scratchpad 的 `ps/*.png`。
- 腳本：scratchpad 的 `ps.sh`、`dl.sh`。

## v0.4.0-rc.1 重測

- **版本：** v0.4.0-rc.1（`526e24b`）
- **執行檔：** `~/.local/bin/omniplay-rc`（`/home/foxdie/.local/opt/omniplay/v0.4.0-rc.1/omniplay`，sha256 開頭 `7948add908d8798e`）
- **判定：** PASS（不用帳號的範圍）
- **日期：** 2026-12-17 00:38～00:39
- **執行環境：** 每次都用新的暫時 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME`，`OMNIPLAY_NO_AUDIO=1`，`NFVIEW_UI_LAYOUT=1`，經主 tree 的 `tools/headless.sh`。只用 `--fake`（`526e24b` 的 `tests/fixtures/browse`）與 Sintel。load 約 30。
- **說明：** 本任務是重構，main 驗收時比較改前與改後。rc 沒有可比較的改前版本。合併後 UX-BAR、UX-NEXT、DEF-SUB-MENU-SCROLL、TD-BAR-REDRAW 改了控制列與選單，layout 與畫面已經不同。所以這次用同樣的腳本確認控制列與選單的功能正常，不做逐行與逐像素比較。

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| 1 regress | PASS | qa-2 的 rc regress：`summary pass=16 diff=0`，`load_max=35.45 lowload=1`（`--max 99 --hold 1`，`--base` 是 platform 的 m187 結果） |
| 1 `browse --fake` | PASS | 腳本：選設定檔、詳細頁、播放 1 集、開音軌與字幕面板選 `nl`、再開面板選音軌 `en`、返回、搜尋 `sintel`、結束。log：`menu panel open focus=Subs`、`subtitles=nl via=menu-key`、`subtitles=nl shown cues=26 latency=228.1ms`、`menu panel focus=Audio via=key`、`audio track=en via=menu`、`back via=Esc`、`license released release_ms=13`、`page=search open`、`quit via=Q`。結束碼 0 |
| 1 `test-play 20` | PASS | 結束碼 0。`frames: shown=481 dropped=0 (0.00%) span=20.50s`。`[ui]` 行 15 行。layout：`bar=0,656..1280,720 play=8,680..48,710 back10=56,680..96,710 fwd10=104,680..144,710 fullscreen=1202,680..1272,710 panel=1084,680..1194,710 volume=958,685..1068,705 mute=910,680..950,710 title=296,676..890,714` |
| 2 截圖 | PASS | `test-play 30`，暫停並跳到 60 秒。視窗模式開字幕面板：`split-win.png` 1280x720。全螢幕開音軌面板：`split-fs.png` 1920x1080。log 有 `menu panel open focus=Subs`、`menu panel closed via=button`、`fullscreen=true via=F`、`menu panel open focus=Audio`。結束碼 0 |
| 3 行數 | PASS | `526e24b`：`src/ui.rs` 2333 行，`src/player_bar.rs` 396 行，`src/player_menu.rs` 386 行。分割後的 2 個檔仍在。`ui.rs` 比分割前的 2554 行少 221 行 |
| 4 `cargo test`、clippy | PASS | rc 的 `cargo test --release --locked`（platform，`docs/releases/v0.4.0-rc.1.log`，`526e24b`）：lib 587 passed，0 failed，4 ignored。omniplay bin 19 passed。rc 沒有跑 clippy，clippy 以合併時 platform 的結果為準 |

- `git diff 41bcc65 526e24b`：`src/player_bar.rs` 279 行，`src/player_menu.rs` 432 行。`41bcc65` 之後改到 `ui.rs`、`player_bar.rs`、`player_menu.rs` 的 commit 有 11 個（含合併）。

### 沒有重測的項目

- 驗收 1、2 的逐行與逐像素比較（AE）：比較對象是合併前的 `d4feaf4`。rc 的控制列已經改過，沒有可比較的版本。

原始資料：scratchpad 的 `D1/func.sh`、`D1/func.log`、`D1/func/split-*.log`、`D1/func/split-*.png`、`D1/func/br-*.png`（本機，沒有 commit）。
