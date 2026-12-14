# QA 報告：G4-RENDER

- **判定：** PASS
- **版本：** main `a38ac14`（合併 commit `1d1424a`）。不是 rc。出 rc 後要用 `nfview-rc` 重測。
- **執行檔：** 主 tree 的 `target/release/nfview`
- **字型：** `/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc`，粗體 `NotoSansCJK-Bold.ttc`
- **日期：** 2026-12-14
- **Netflix 實測：** 不需要。

## 驗收條件結果

| 條件 | 結果 | 證據 |
|---|---|---|
| 1. REQ-PLAY-053 字幕時間，各 10 次，`diff` 小於 100 ms | PASS | zh-Hant 28 次變化，最大 1.1 ms。en 13 次變化，最大 4.5 ms |
| 2. REQ-PLAY-054 中文與樣式 | PASS | 13 張截圖都正確。見「條件 2」 |
| 3. REQ-PLAY-055 沒有 CJK 字型 | PASS | stderr 有警告，視窗照常開啟，rc=0 |
| 4. `cargo test --lib subs` 含 `<rt>` 測試 | PASS | `32 passed; 0 failed`，含 `ruby_annotation_dropped`、`ruby_unclosed_rt_ends_at_ruby_close` |
| 5. 效能：字幕不變時 CPU 接近 0 | PASS | `cpu_avg=0.1% cpu_max=0.9% pss_avg=160MiB` |
| 6. clippy：新檔沒有警告 | PASS | `subs_render.rs`、`test_subs_render.rs`、`subs.rs` 都沒有警告 |

## 條件 1

`diff` 是程式自己算的值：重畫時的單調時鐘時間減去 cue 邊界時間。這個值不含合成器與螢幕的延遲。

`nfview test-subs-render tests/fixtures/subs/zh-Hant.vtt --secs 35`（rc=0）：

```
t=0.500 cue=0.500->2.500 diff=0.1
t=2.501 cue=0.500->2.500 diff=0.8
t=3.000 cue=3.000->5.000 diff=0.1
t=5.001 cue=3.000->5.000 diff=0.8
t=5.500 cue=5.500->7.500 diff=0.1
t=7.501 cue=5.500->7.500 diff=0.9
t=8.000 cue=8.000->10.000 diff=0.1
t=10.000 cue=8.000->10.000 diff=0.4
t=10.501 cue=10.500->12.500 diff=1.1
t=12.501 cue=10.500->12.500 diff=0.9
t=13.000 cue=13.000->15.000 diff=0.1
t=15.000 cue=13.000->15.000 diff=0.5
t=15.500 cue=15.500->17.500 diff=0.1
t=17.500 cue=15.500->17.500 diff=0.2
t=18.000 cue=18.000->21.000 diff=0.1
t=19.000 cue=19.000->22.000 diff=0.4
t=21.000 cue=18.000->21.000 diff=0.3
t=22.000 cue=19.000->22.000 diff=0.1
t=22.500 cue=22.500->24.500 diff=0.1
t=24.500 cue=22.500->24.500 diff=0.4
t=25.000 cue=25.000->27.000 diff=0.1
t=27.001 cue=25.000->27.000 diff=0.5
t=27.500 cue=27.500->29.500 diff=0.1
t=29.500 cue=27.500->29.500 diff=0.3
t=30.000 cue=30.000->32.000 diff=0.1
t=32.001 cue=30.000->32.000 diff=0.5
t=32.500 cue=32.500->34.500 diff=0.1
t=34.500 cue=32.500->34.500 diff=0.2
```

`nfview test-subs-render en --from 100 --secs 30`（rc=0）：

```
t=107.250 cue=107.250->109.220 diff=0.1
t=109.221 cue=107.250->109.220 diff=0.8
t=111.805 cue=111.800->115.800 diff=4.5
t=115.801 cue=111.800->115.800 diff=0.6
t=118.000 cue=118.000->121.450 diff=0.2
t=121.451 cue=118.000->121.450 diff=0.8
t=121.750 cue=121.750->124.800 diff=0.3
t=124.800 cue=121.750->124.800 diff=0.5
t=125.250 cue=125.250->126.300 diff=0.1
t=126.300 cue=125.250->126.300 diff=0.3
t=127.500 cue=127.500->129.000 diff=0.3
t=129.000 cue=127.500->129.000 diff=0.3
t=129.400 cue=129.400->133.800 diff=0.1
```

## 條件 2

每張圖的指令是 `nfview test-subs-render tests/fixtures/subs/zh-Hant.vtt --at <秒> --secs 3`，第 1.8 秒用 `spectacle -b -n -a` 截視窗。13 次都 rc=0。截圖看完後已刪除。

| `--at` | cue | 結果 |
|---|---|---|
| 1 | 1 一般中文 | 底部置中，中文與全形標點正常，沒有方框 |
| 4 | 2 `<i>` | 整句斜體 |
| 6 | 3 `<b>` | 整句粗體 |
| 9 | 4 `<i>` 內有 `<b>` | 整句斜體，「粗斜體」三字是粗斜體 |
| 11 | 5 `line:5%` | 字幕在畫面區上方，水平置中 |
| 14 | 6 `position:10% align:start` | 字幕靠左，起點約在畫面寬度 10% |
| 16 | 7 `position:90% align:end` | 字幕靠右，終點約在畫面寬度 90% |
| 20 | 8、9 重疊 | 2 則都顯示。較晚的第 9 則在上，第 8 則在下，沒有重疊在一起 |
| 23 | 10 兩行 | 2 行都顯示，各自置中 |
| 26 | 11 entity | 「前面有方向標記，中間有不換行空白 與反向標記。」`&lrm;` `&rlm;` 沒有顯示成方框，`&nbsp;` 顯示成空白 |
| 28 | 12 `<ruby>` | 「漢字上方的注音不應顯示。」注音沒有顯示 |
| 31 | 13 中英混排 | 英文與中文基線對齊，沒有方框 |
| 33.5 | 14 左上角斜體 | 字幕在左上，斜體 |

`--at 26` 第 1 次截到的畫面是第 1 則字幕，但同一次執行的 stdout 是 `t=26.000 cues=[25.000->27.000]`，程式選的 cue 正確。重跑 2 次，畫面都是第 11 則。推測第 1 次截圖時，合成器給的是舊的視窗內容，不是程式的問題。

## 條件 3

`NFVIEW_NO_CJK_FONT=1 nfview test-subs-render tests/fixtures/subs/zh-Hant.vtt --at 1 --secs 3`：

```
cues: 14
t=1.000 cues=[0.500->2.500]
warning: no CJK font found (fc-match 'Noto Sans CJK TC'); subtitles use the default font, CJK text shows as boxes
font: egui default
```

rc=0。視窗開啟 3 秒後自己關閉。

## 條件 5

`nfview test-subs-render en --from 100 --secs 30` 播放中，第 6 秒起量 20 秒：

```
cpu_avg=0.1% cpu_max=0.9% pss_avg=160MiB pss_max=161MiB procs=1 secs=20
```

## 條件 6

`cargo clippy --lib --bin nfview` 的警告位置：

```
src/audio.rs:89  src/bin/nfview/commands/test_audio.rs:127  src/cdm.rs:353 (2)
src/ffdec.rs:60 (2)  src/mp4.rs:100  src/mp4.rs:444 (2)  src/msl.rs:103
src/netflix.rs:56  src/netflix.rs:144  src/player.rs:152  src/player.rs:192  src/player.rs:381
```

都不在 `src/subs_render.rs`、`src/bin/nfview/commands/test_subs_render.rs`、`src/subs.rs`。

## v0.2.0-rc.2 重測

- **版本：** v0.2.0-rc.3（`0eea37a`）。沿用 v0.2.0-rc.2 的結果，rc.3 的差異只有 nfplay。下表的結果是 v0.2.0-rc.2（`e66788a`）的執行檔測得（pm 決定，`handoff/KICKOFF-pm.md`）
- **執行檔：** `~/.local/bin/nfview-rc`（`/home/foxdie/.local/opt/nfplay/v0.2.0-rc.2/nfview`）
- **日期：** 2026-12-14 17:09～17:12
- **執行環境：** 主 tree 的 `tools/headless.sh`，聲音送 `nfnull`。
- **結論：** 條件 1、3、5 PASS。條件 2 沒有重測。條件 4、6 是原始碼項目。

| 項目 | 結果 | 證據 |
|---|---|---|
| 1 字幕時間 `diff` < 100 ms | PASS | zh-Hant 28 次變化，最大 7.3 ms。en 13 次變化，最大 0.9 ms |
| 3 沒有 CJK 字型 | PASS | 印出 `warning: no CJK font found ...`，`font: egui default`，rc=0 |
| 5 字幕不變時 CPU | PASS | `cpu_avg=0.1% cpu_max=1.0% pss_avg=161MiB` |

- 條件 2（樣式）要截圖比對。繪製程式和 main 報告時相同，這次沒有重測。

原始資料：`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/rc022/`（本機，沒有 commit）。
