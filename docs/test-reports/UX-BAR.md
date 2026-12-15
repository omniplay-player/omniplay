# 測試報告：UX-BAR

- **Issue／PR：** issue #153，PR #161（head `f9ba930`）
- **Review：** 第 2 輪 PASS（PR #161 留言）
- **合併 commit：** `35843f9`（`tools/issue.py merge 161`）
- **版號線：** v0.4.0
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-15

## 改動檔案（合併 commit 相對 main）

```
 docs/usage.md                          |  49 ++++++--
 src/bin/omniplay/commands/play.rs      |   9 +-
 src/bin/omniplay/commands/test_hls.rs  |   1 +
 src/bin/omniplay/commands/test_play.rs |   1 +
 src/browse.rs                          |  47 +++++++-
 src/player_bar.rs                      | 157 ++++++++++++++++++++------
 src/player_menu.rs                     | 198 ++++++++++++++++++++++-----------
 src/ui.rs                              | 180 ++++++++++++++++++++++--------
 tests/fixtures/subs/two-line.vtt       |  13 +++
 9 files changed, 501 insertions(+), 154 deletions(-)
```

播放器控制列改版：倒退與快轉 10 秒、片名、「音軌與字幕」面板（`A` 鍵）、視窗模式的控制列自動隱藏、字幕避開控制列。

## 檢查程序

1. 第 1 次合併（head `7b7b06b`）build 失敗：D1-PLAY 新增的 `ui::Config` 初始化沒有 `bar_title`（`src/bin/omniplay/commands/play.rs:175`）。swe-90 merge main 並補上後，第 2 輪 review PASS。
2. 合併前，把 DEF-PLAY-URL 合併後（`14b53bf`）的 `omniplay` 當作 base。
3. 合併經 `tools/lowload.sh --max 99` 取得 `nfperf.lock` 後執行（等待 1416 s），再執行 `tools/issue.py merge 161`。
4. 合併後，把 platform-merge 的 `omniplay`（`5ccfefe`，程式和 `35843f9` 相同）複製出來實測。
5. base 與新版各跑 1 次下面的項目。全部經 `tools/lowload.sh --max 4` 執行。每次用新的暫時 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME`。只用 `--fake` 與 Sintel。
6. 比對 log 前，去掉時間欄位（`t`、`epoch`、`latency`、`pos`、各種 `ms`）與暫時路徑。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 366 passed，2 ignored，0 failed（合併前 362）。`omniplay` 執行檔 9 passed |
| clippy | `cargo clippy --release --locked --all-targets -- -D warnings`（platform-merge） | exit 0 |
| 合併與 push | `tools/issue.py merge 161` | `MERGED PR #161 (UX-BAR) as 35843f9; pushed main` |
| 條件 3：`browse --fake` | 首頁、詳細頁、播第 1 集、開字幕選單（base `tap=1084,695`，新版 `key=a`）、下移、Enter（選 nl）、`Esc`、`Esc`、`Q` | 2 個都 exit 0。`[ui]`、`[browse]` 行 56 對 59。差異見下方 |
| layout | `NFVIEW_UI_LAYOUT=1 headless.sh omniplay test-play 20` | exit 0。新版：`bar=0,656..1280,720 play=8,680..48,710 back10=56,680..96,710 fwd10=104,680..144,710 fullscreen=1202,680..1272,710 panel=1084,680..1194,710 volume=958,685..1068,705 mute=910,680..950,710 title=296,676..890,714 subs=none`。控制列隱藏時：`bar=hidden subs=none` |
| 截圖 | `test-play 30`，腳本 `2:key=space;3:seek=60;5:menu=subs;7:shot=win.png;8:key=escape;9:key=f;12:menu=audio;14:shot=fs.png;15:key=escape;17:shot=fs-plain.png;18:key=q` | 2 個都 exit 0。新版 `win.png`（1280x720）：面板 2 欄「音軌」「字幕」，焦點在字幕的「關閉」。`fs.png`（1920x1080）：焦點在音軌的 en，按鈕是「視窗」。控制列只有文字與自己畫的圖示 |
| regress | `tools/regress.sh --base <14b53bf 的結果>` | `summary pass=16 diff=0`，exit 0 |

`browse --fake` 的差異（去掉時間欄位後）：

- 新行 `[ui] bar title: 燈塔密碼 35　第 1 季第 1 集　第 1 集：山城`。
- `menu Subs open: …` 變成 `menu panel open focus=Subs audio: en (current en) subs: 關閉 nl en fr de it pl pt ru es vi (current 關閉)`。
- 新行 `[ui] bar hidden (idle)` 與 `[ui] bar shown (idle)` 各 1 行（REQ-UX-022）。
- `[browse] script tap=1084,695` 變成 `[browse] script key=a`（腳本不同）。
- 2 個版本都有 `subtitles=nl via=menu-key`、`play end id=95034000 via=Esc license released`、`page=details back from play`。

- 實測項目的 `load_max=6.07`，regress 的 `load_max=4.52`，都是 `lowload=0`。原因是本機有 3 個不屬於本專案的 `qemu-system-x86` 持續使用 CPU。這些項目只看結束碼、log 與畫面，regress 的同步誤差在門檻內，所以採用。

## 沒有驗證的項目

- 條件 2（REQ-UX-026 的字幕避開控制列，Sintel 與 Angel One）：以 PR 內文為準。
- Disney+ 播放時控制列沒有片名：lead 決定併入 M3 處理。
- 視窗模式在拖曳或播完時每 5 ms 重畫（review 非阻擋觀察 1）：pm 另外登錄小任務。

## 交給 qa

- 照 issue #153 的驗收條件（REQ-UX-020、021、022、024、026、050、051）。
- UX-NEXT（PR #160）要再 merge main 後才能合併。
