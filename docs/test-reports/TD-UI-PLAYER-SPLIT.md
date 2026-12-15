# 測試報告：TD-UI-PLAYER-SPLIT

- **Issue／PR：** issue #149，PR #150（head `f03286a`）
- **Review：** PASS（PR #150 留言）
- **合併 commit：** `41bcc65`（`tools/issue.py merge 150`）
- **版號線：** v0.4.0
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-15

## 改動檔案（合併 commit 相對 main）

```
 src/lib.rs         |   2 +
 src/player_bar.rs  | 273 +++++++++++++++++++++++++++++++++
 src/player_menu.rs | 134 +++++++++++++++++
 src/ui.rs          | 434 +++++------------------------------------------------
 4 files changed, 445 insertions(+), 398 deletions(-)
```

把播放器的控制列與選單從 `src/ui.rs` 搬到 2 個新檔。行為不變。

## 檢查程序

1. 合併前，把 platform-merge 的 `omniplay`（`7ae9ebc` 的程式）複製成 base。
2. 合併經 `tools/lowload.sh --max 99` 取得 `nfperf.lock` 後執行，再執行 `tools/issue.py merge 150`。
3. base 與合併後的執行檔各跑 1 次下面的項目，全部經 `tools/lowload.sh --max 4`（`load_max=3.08`，`lowload=1`）。每次用新的暫時 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME`。只用 `--fake` 與 Sintel。
4. 比對 log 前，去掉時間欄位（`t`、`epoch`、`latency`、`pos`、各種 `ms`）與暫時路徑。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 319 passed，1 ignored，0 failed（和合併前相同） |
| clippy | `cargo clippy --release --locked --all-targets -- -D warnings`（platform-merge） | exit 0 |
| 合併與 push | `tools/issue.py merge 150` | `MERGED PR #150 (TD-UI-PLAYER-SPLIT) as 41bcc65; pushed main` |
| 條件 1：regress | `tools/regress.sh --base <7ae9ebc 的結果>` | `summary pass=16 diff=0`，exit 0 |
| 條件 1：`browse --fake` | PR 的腳本：首頁、詳細頁、播 1 集、字幕選單選 nl、音軌選單選 en、返回、首頁、搜尋 `sintel`、離開 | 2 次都 exit 0。`[ui]`、`[browse]` 行 68 對 68，diff 0 |
| 條件 1：`test-play 20` | `NFVIEW_UI_LAYOUT=1` | `[ui] layout` 行相同：`ppp=1 bar=0,656..1280,720 play=8,680..48,710 fullscreen=1202,680..1272,710 audio=1142,680..1194,710 subs=1034,680..1134,710 volume=908,685..1018,705 mute=860,680..900,710`。`[ui]` 行 12 對 12，diff 0 |
| 條件 2：截圖 | `test-play 30`，腳本 `2:key=space;3:seek=60;5:menu=subs;7:shot=win.png;8:menu=subs;9:key=f;12:menu=audio;14:shot=fs.png;15:key=q` | `magick compare -metric AE`：`win.png`（1280x720，字幕選單）0 像素不同，`fs.png`（1920x1080，音軌選單）0 像素不同 |

- 截圖那次的 `[ui]` 行 30 對 30，只有 1 行不同：`seek via=click` 的 `from=`（0.821 對 0.949）。這是按一下進度條時的播放位置，和時間有關，不是行為差異。

## 交給 qa

- 照 issue #149 的驗收條件。本任務沒有使用者可見的改變。
