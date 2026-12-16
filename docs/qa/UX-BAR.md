# qa 報告：UX-BAR

- **Issue／PR：** issue #153，PR #161（合併 commit `35843f9`）
- **版本：** 改前 `f3dd19d`（合併 commit 的第 1 個 parent），改後 `35843f9`。2 版都用 `git archive` 取出，各自 build。不是 rc。
- **日期：** 2026-12-15
- **執行環境：** 每次執行用新的暫時 `HOME` 與 `XDG_*`，設 `NFVIEW_UI_LAYOUT=1`。開視窗的指令都加主 tree 的 `tools/headless.sh` 字首。只用 `--fake`、Sintel、Angel One。沒有播放 Netflix 或 Disney+。
- **結論：** PASS（REQ-UX-020、021、022、024、026、050、051 與 issue 的補充 1～4）。

## 結果

| 條件 | 結果 | 證據 |
|---|---|---|
| REQ-UX-020 片名與集名 | PASS | 電影（`test-play 20`）：`[ui] bar title: Sintel`，截圖只有片名。影集（`browse --fake` 播放第 1 集）：`[ui] bar title: 燈塔密碼 35　第 1 季第 1 集　第 1 集：山城`。假資料 `titles.json` 的片名是「燈塔密碼 35」，第 1 季第 1 集的集名是「第 1 集：山城」，兩者相同。全螢幕截圖的控制列文字也相同 |
| REQ-UX-021 前後 10 秒 | PASS | `test-play 30` 先跳到 300 秒，點往後 10 秒 5 次，再點往前 10 秒 5 次（`tap` 點控制列的按鈕）。每次的 `target` 和 `from` 剛好差 10.000 秒：往後 301.561→291.561→281.561→271.561→261.561→251.571，往前 252.273→262.273、262.444→272.444、273.029→283.029、283.190→293.190、293.396→303.396。誤差 0 秒 |
| REQ-UX-022 自動隱藏 | PASS | 視窗模式：滑鼠在 2.001 秒移動，5.013 秒隱藏（`idle 3000ms`）。8.000 秒移動，8.012 秒出現（12 ms）。10 秒按空白鍵暫停，到 16 秒截圖時仍然顯示，期間沒有 `bar hidden`。全螢幕：19 秒移動，22.017 秒隱藏（`idle 3005ms`）。25.000 秒移動，25.012 秒出現。27 秒暫停，到 33 秒仍然顯示 |
| REQ-UX-022 選單開啟時 | PASS（看程式） | 實測時每 1～2 秒送 1 個按鍵，按鍵也會重設 3 秒的計時，所以 log 不能單獨證明。`src/player_bar.rs:70`：`self.menu.is_some()` 時控制列顯示。`bar_hide_in()` 在選單開啟時不排隱藏 |
| REQ-UX-024 面板 | PASS | 截圖是 1 個面板，左欄「音軌」，右欄「字幕」。log：`audio: en fr de it es`，`subs: 關閉 en el fr pt-BR`。和 `[hls] master` 的 `audio 5 (en,fr,de,it,es); subtitles 4` 相同。選 fr：`audio track=fr via=menu`。選 en：`subtitles=en shown cues=16` |
| REQ-UX-024 `C` 鍵 | PASS | 沒有預設字幕語言。3 秒按 `c`：`subtitles=en via=C`，`shown cues=16`。8 秒再按：`subtitles=關閉 via=C` |
| REQ-UX-026 (1)～(3) Sintel | PASS | 用 `tests/fixtures/subs/two-line.vtt` 的 2 行 cue。視窗模式與全螢幕各顯示 3 次、隱藏 2 次，見下表 |
| REQ-UX-026 (4) Angel One | PASS | 英文字幕，視窗模式與全螢幕各顯示 3 次、隱藏 2 次，見下表 |
| REQ-UX-050 中性外觀 | PASS | 截圖的控制列只有文字（片名、時間、「音軌與字幕」、「全螢幕」、「視窗」）與中性圖示（播放、暫停、往前與往後 10 秒、音量），顏色沿用原本的介面 |
| REQ-UX-051 只用按鍵 | PASS | 面板用 `a` 開啟，用方向鍵與 `Enter` 選音軌和字幕。`docs/usage.md`（`35843f9`）第 6 節的快捷鍵表有 `A`（第 449 行），`C` 照舊（第 448 行）。sttc lint：`0 finding(s)` |
| 補充 3：`browse --fake` | PASS | 首頁、詳細頁、播放第 1 集、開面板、選字幕、返回，改前與改後的 log 比對（去掉時間欄位後排序）。改前用 `tap` 點字幕按鈕，改後用 `a`。差異只有：多 3 行 `bar hidden`／`bar shown`、多 1 行 `bar title`，字幕選單的行換成 `menu panel open`。其他行相同 |
| 補充 3：regress | PASS | 改前：`lowload=1`。改後用 `--base <改前的結果>`：`summary pass=16 diff=0`，`load_max=16.19`，`lowload=0`。依決定 79 採用 |
| 補充 4：`cargo test` | PASS | 改前 lib 362 passed，改後 366 passed，都是 0 failed、2 ignored。新測試 `player_bar::tests::bar_title_text`、`time_format`、`browse::tests::bar_title_from_details`、`ui::tests::subtitles_lift_above_the_bar`、`script_points` 都 ok。clippy 以 platform 的報告為準（exit 0），qa 沒有執行 |

REQ-UX-026 的字幕區。數值是 log 中 `subs=` 欄位的上緣與下緣，單位 px：

| 內容與模式 | 控制列頂端 | 控制列顯示時 | 控制列隱藏時 | 隱藏前後的差 |
|---|---|---|---|---|
| Sintel 視窗模式 | 656 | 532.2～599.9（距離 56.1） | 532.2～599.9 ×2 | 0 |
| Sintel 全螢幕 | 1016 | 797.8～900.3（距離 115.7） | 797.8～900.3 ×2 | 0 |
| Angel One 視窗模式 | 656 | 607.1～647.3、555.1～647.3（距離 8.7） | 641.1～681.3、589.1～681.3 | 下緣都是 681.3，差 0 |
| Angel One 全螢幕 | 1016 | 869.7～1007.9、871.7～1007.9（距離 8.1） | 884.7～1022.9 ×2、885.7～1021.9 | 下緣 1022.9 與 1021.9，差 1 |

- 每次控制列顯示時，字幕下緣都在控制列頂端上方，沒有重疊。
- Angel One：控制列顯示時字幕往上移，視窗模式移 34 px，全螢幕移 15 px。隱藏時下緣回到原位，差 ≤ 1 px。全螢幕差 1 px 的是另 1 個 cue（文字的高度不同）。
- Sintel：字幕在影片的範圍內，原位已在控制列上方 56 px 以上，所以位置不需要移動，log 的位置顯示和隱藏都相同。

## 說明

- `browse --fake` 的 `NFVIEW_UI_SCRIPT` 不支援 `move`（log：`script: unknown action move=640,400`）。所以影集的視窗模式截圖沒有控制列。影集的片名以 log 的 `bar title` 與全螢幕截圖為準（按 `f` 會顯示控制列）。
- REQ-UX-022 的游標隱藏：log 不記錄游標，截圖不包含游標。程式的註解與做法是游標和控制列一起隱藏（`src/ui.rs`），qa 只確認控制列的時間。
- REQ-UX-021：第 2 次往後 10 秒的畫面還沒出現，第 3 次點選就取代了它（`superseded`，`first_pts=-`）。時間顯示仍然正確。
- 第 1 輪的 Sintel 字幕實測沒有開字幕（預設語言 `zh-Hant` 不在清單中，字幕關閉），log 都是 `subs=none`。qa 設 `OMNIPLAY_SUB_LANG=two-line` 重做。上表是重做的結果。

## 沒有驗證的項目

- 用真實帳號的內容播放：issue 限定只用 `--fake`、Sintel、Angel One。

## 原始資料

- 第 1 輪：scratchpad 的 `ux.sh`、`ux.log`、`ux/`（log 與截圖）。
- 重做（REQ-UX-026、`C` 鍵）：scratchpad 的 `ux2.sh`、`ux2.log`、`ux2/`、`uxlay.py`。

## v0.4.0-rc.1 重測

- **版本：** v0.4.0-rc.1（`526e24b`）
- **執行檔：** `~/.local/bin/omniplay-rc`（`/home/foxdie/.local/opt/omniplay/v0.4.0-rc.1/omniplay`，sha256 開頭 `7948add908d8798e`）
- **判定：** PASS（不用帳號的範圍）
- **日期：** 2026-12-17 00:32～00:37
- **執行環境：** 每次執行用新的暫時 `HOME` 與 `XDG_*`，設 `OMNIPLAY_NO_AUDIO=1` 與 `NFVIEW_UI_LAYOUT=1`。音軌切換的 1 次不設 `OMNIPLAY_NO_AUDIO`（聲音送到 headless.sh 的 null sink）。開視窗的指令都加主 tree 的 `tools/headless.sh`。假資料與字幕檔取自 `526e24b`。只用 `--fake`、Sintel、Angel One。load 約 29～34（`/proc/loadavg` 第 1 欄）。

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| REQ-UX-020 片名與集名 | PASS | 電影（`test-play 20`）：`[ui] bar title: Sintel`。影集（`browse --fake` 播放第 1 集）：`[ui] bar title: 燈塔密碼 35　第 1 季第 1 集　第 1 集：山城`。全螢幕截圖的控制列文字相同 |
| REQ-UX-021 前後 10 秒 | PASS | `test-play 30` 跳到 300 秒，點往後 10 秒 5 次、往前 10 秒 5 次。往後：300.989→290.989、291.020→281.020、281.343→271.343、271.615→261.615、261.900→251.900。往前：252.617→262.617、262.644→272.644、273.249→283.249、283.249→293.249、293.249→303.249。10 次的差都是 10.000 秒 |
| REQ-UX-022 自動隱藏 | PASS | 視窗模式：2.009 秒移動滑鼠，5.043 秒隱藏（`idle 3023ms`）。8.001 秒移動，8.013 秒出現。10 秒暫停，到 16 秒沒有 `bar hidden`。全螢幕：19.003 秒移動，22.037 秒隱藏（`idle 3016ms`）。25.002 秒移動，25.012 秒出現。27 秒暫停，到 33 秒沒有 `bar hidden` |
| REQ-UX-024 面板 | PASS | Angel One：`audio en fr de it es`，`subs 關閉 en el fr pt-BR`，和 `[hls] master` 的 `audio 5 (en,fr,de,it,es); subtitles 4` 相同。截圖是 1 個面板，左欄「音軌」，右欄「字幕」。選 fr：`audio track=fr via=menu pos=4.913`。選 en：`subtitles=en via=menu-key`，`shown cues=16` |
| REQ-UX-024 `C` 鍵 | PASS | 沒有預設字幕語言。3 秒按 `c`：`subtitles=en via=C`，`shown cues=16`。8 秒再按：`subtitles=關閉 via=C` |
| REQ-UX-026 (1)～(3) Sintel | PASS | `two-line.vtt`。視窗模式：控制列頂端 656，字幕 532.2～599.9（距離 56.1），隱藏時相同。全螢幕：頂端 1016，字幕 797.8～900.3（距離 115.7），隱藏時相同。2 種模式各顯示 3 次、隱藏 2 次 |
| REQ-UX-026 (4) Angel One | PASS | 視窗模式：顯示時 607.1～647.3、555.1～647.3（距離 8.7），隱藏時 641.1～681.3、589.1～681.3。全螢幕：顯示時 869.7～1007.9、871.7～1007.9（距離 8.1），隱藏時 884.7～1022.9、885.7～1021.9。每次都沒有重疊。和 main 驗收的數值相同 |
| REQ-UX-050 中性外觀 | PASS | 截圖的控制列只有文字（片名、時間、「音軌與字幕」、「全螢幕」、「視窗」）與中性圖示 |
| REQ-UX-051 文件 | PASS | `git diff 35843f9 526e24b -- docs/usage.md`：531 行（之後的任務加的段落）。`526e24b` 的快捷鍵表仍有 `C`（第 802 行）與 `A`（第 803 行）。sttc lint：`0 finding(s)` |
| 補充 3：`browse --fake` | PASS | 首頁、詳細頁、播放第 1 集、`a` 開面板、選字幕、返回、搜尋。exit 0，84 行。`menu panel open`、`subtitles=nl via=menu-key`、`play end ... license released` 都有 |
| 補充 3：regress | — | qa-2 的 rc regress：`summary pass=16 diff=0`，`load_max=35.45 lowload=1`（`--max 99 --hold 1`，`--base` 是 platform 的 m187 結果） |
| 補充 4：`cargo test` | — | rc 的 `cargo test --release --locked`（platform，`docs/releases/v0.4.0-rc.1.log`，`526e24b`）：lib 587 passed，0 failed，4 ignored。omniplay bin 19 passed。rc 沒有跑 clippy，clippy 以合併時 platform 的結果為準 |

- 第 1 次的音軌切換設了 `OMNIPLAY_NO_AUDIO=1`，log 是 `audio track=fr via=menu ignored (no audio)`。改成有聲音輸出（null sink）再做 1 次，上表是第 2 次的結果。
- REQ-MSV-061 的 2 個搜尋式：10 個 log，0 個檔案。

### 沒有重測的項目

- 用真實帳號的內容播放：main 驗收也沒有做（issue 限定 `--fake`、Sintel、Angel One）。

### 原始資料

- qa-2 scratchpad 的 `D2/uxbar.sh`、`D2/h24a.sh`、`D2/uxbar.txt`、`D2/uxbar/`。
