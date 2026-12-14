# qa 報告：G6-UI

- **Issue：** issue #14
- **版本：** main `489ce8f`（含 G6-UI）
- **日期：** 2026-12-14
- **執行環境：** 主 tree 的 `tools/headless.sh`，加 `NFVIEW_AUDIO_STATS=1`，用 `NFVIEW_UI_SCRIPT` 操作。聲音送 `nfnull`。測試內容從 `storage.googleapis.com` 下載。測試期間 load average 14～30。
- **結論：** PASS（驗收條件 1～9 全部通過）。`superseded` 的行依 lead 決定 47 判定。

## 結果

| 條件 | 結果 | 證據 |
|---|---|---|
| 1 進度條 | PASS | 見「條件 1」。2 次共 20 筆，`resume_ms` 459～1818，都 ≤ 3000。`bar=` 和目標相同（例如 `bar=12:57` 對 777.7）。`sync_p95_2s` ≤ 14.8 ms |
| 1 字幕 | PASS | 目標 8.0、13.5、20.0 在 cue 內，`subtitles after seek ... latency=0ms`。目標 27.3 不在 cue 內（下一個 cue 從 27.500 開始），27.501 時顯示 |
| 2 方向鍵 | PASS | 見「條件 2」。2 次各 right 10 次、left 10 次，每次 `target = from ± 10.000`。`resume_ms` 最大 2339，都 ≤ 3000 |
| 2 5 s 時按 left | PASS | `seek via=left target=0.000 from=3.632`，`first_pts=0.000` |
| 3 片尾 | PASS | `seek=878` 後 `ended (last frame stays; play button = replay) pos=888.042s`，程序沒有結束。20 s 時 `key=space`：`seek via=replay target=0.000`，`first_pts=0.000` |
| 4 暫停中跳轉 | PASS | `seek frame shown pts=300.000 bar=5:00`，`frame_ms=646`，`resume_ms=-`（保持暫停）。之後 4 行 stats 都是 `frames=0`。`key=space` 後 `frames=27648 rms_src=-18.8` |
| 5 音軌 | PASS | 見「條件 5」 |
| 6 網路 | PASS | `NFVIEW_INJECT_NET_ERR=20:30`：audio 與 video 各 3 次重試後 `paused: 網路中斷，已暫停播放。請檢查網路後按播放繼續。`。50 s 時 `key=space`，`resume_ms=1301`，位置 25.632 → `first_pts=25.667` |
| 7 選單開啟時 | PASS | `menu Subs open` 後 `key Right ignored (menu open)`、`key Left ignored (menu open)`。關閉選單後 `key=right` 正常跳轉 |
| 8 行為回歸 | PASS | TD-UI-REPAINT 條件 2 的腳本，動作序列相同。差 1 處，見「條件 8」 |
| 8 `test-play 30` | PASS | 結束碼 0，`dropped=0 (0.00%)`，`p95|err|=1.8ms`，`nonmono=0` |
| 9 單元測試、clippy | PASS | `test result: ok. 130 passed; 0 failed`。clippy 警告的檔案和行是 `audio.rs`、`test_audio.rs`、`cdm.rs`、`ffdec.rs`、`mp4.rs`、`msl.rs`、`netflix.rs`、`player.rs`，沒有 `ui.rs` 與 `engine.rs` |
| core dump | 沒有 | 測試前 0，測試後 0 |

## 條件 1

10 個目標，3 個在 fragment 開頭（300、500、584）。腳本每 5 s 跳 1 次，加 `--subs tests/fixtures/subs/zh-Hant.vtt`。

| 目標 | fragment 開頭 | 第 1 次 `resume_ms` | 第 2 次 `resume_ms` | `bar=` |
|---|---|---|---|---|
| 8.0 | 否 | 609 | 1347 | 0:08 |
| 300 | 是 | 842 | 1125 | 5:00 |
| 13.5 | 否 | 1149 | 1075 | 0:13 |
| 500 | 是 | 1384 | 927 | 8:20 |
| 27.3 | 否 | 1456 | 1360 | 0:27 |
| 584 | 是 | 724 | 459 | 9:44 |
| 101.1 | 否 | 1057 | 1014 | 1:41 |
| 20.0 | 否 | 986 | 906 | 0:20 |
| 650.3 | 否 | 1423 | 1268 | 10:50 |
| 777.7 | 否 | 1818 | 1308 | 12:57 |

- 本條件的門檻是 3000 ms（issue #14）。fragment 開頭的 6 筆中，2 筆超過 1000（1125、1384）。REQ-PLAY-021 的 1000 ms 門檻在 G6-SEEK 判定。
- 2 次執行的 `dropped` 是 0.11%、0.00%，`nonmono=0`。

## 條件 2

- 第 1 次：`seek done` 20 行（含開頭的 `seek=300`，最後 1 次在 `quit` 前還沒完成）。12 行是 `superseded`，都有 `resume_ms`（決定 47 的 A 類），B 類 0 筆。最大 2339 ms（`target=394.020`）。
- 第 2 次：`seek done` 21 行，12 行是 A 類，B 類 0 筆。最大 1911 ms。
- 每次的 `from` 到 `target` 都是 ±10.000 s。`first_pts` 和目標相差 ≤ 0.042 s。

## 條件 5

`--content angel`。`menu=audio` 時 `menu Audio open: en es fr it de`，和音軌清單相同。

| 切換 | 切換時位置 | 第一行新語言的 stats | `rms_src` | `resume_ms` |
|---|---|---|---|---|
| es | 2.639 | `t=2.639 track=es` | -30.2 | 1599 |
| fr | 5.058 | `t=5.997 track=fr` | -28.0 | 640 |
| it | 8.411 | `t=9.329 track=it` | -33.5 | 680 |
| de | 11.743 | `t=11.979 track=de` | -25.4 | 1365 |
| en | 14.202 | `t=14.504 track=en` | -24.9 | 305 |

- 5 次都在 1 s 內換成新語言，`rms_src` 都 > -60 dBFS。
- stats 的位置連續（例如 2.639 → 3.629 → 4.629），切換前後的時間差 < 1 s。

## 條件 8

和 TD-UI-REPAINT 的基準相比，`sub=en` 之後的行不同：

```
基準：  [ui] subtitles=en shown (cached)
本次：  [ui] notice: 字幕 en 載入中…
        [ui] notice hidden
        [ui] subtitles=en shown cues=26
```

- 基準的 en 字幕已經在快取。本次在 `sub=en` 時才下載，所以多了載入提示。2 次結果都是顯示 en 字幕。
- 其他動作（暫停、播放、音量、靜音、選單、全螢幕、`Esc`、`Q`）的行完全相同。

## 原始資料

`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/ui6.log` 與同目錄的 `ui6/`（本機，沒有 commit）。

## v0.2.0-rc.2 重測

- **版本：** v0.2.0-rc.3（`0eea37a`）。沿用 v0.2.0-rc.2 的結果，rc.3 的差異只有 nfplay。下表的結果是 v0.2.0-rc.2（`e66788a`）的執行檔測得（pm 決定，`handoff/KICKOFF-pm.md`）
- **執行檔：** `~/.local/bin/nfview-rc`（`/home/foxdie/.local/opt/nfplay/v0.2.0-rc.2/nfview`）
- **日期：** 2026-12-14 18:02～18:10
- **執行環境：** 主 tree 的 `tools/headless.sh`，聲音送 `nfnull`。load 約 3～4。
- **結論：** PASS（條件 1～8 的重測項目，用 main 報告的門檻）。見觀察。

| 項目 | 結果 | 證據 |
|---|---|---|
| 1 進度條 | PASS | 2 次共 20 筆，`resume_ms` 417～1775，都 ≤ 3000 |
| 2 方向鍵 | PASS | 2 次各 right 10 次、left 10 次。`resume_ms` 最大 1716 |
| 2 5 s 時按 left | PASS | `seek via=left target=0.000 from=3.776`，`first_pts=0.000` |
| 3 片尾 | PASS | `ended (last frame stays; play button = replay) pos=888.040s`。20 s 按空白鍵：`seek via=replay target=0.000` |
| 4 暫停中跳轉 | PASS | `frame_ms=532`，`resume_ms=-` |
| 5 音軌 | PASS | es、fr、it、de、en，`resume_ms` 498～832，`sync_p95_2s` ≤ 0.5 ms |
| 6 網路 | PASS | 重試後暫停並顯示中文訊息，按播放後 `resume_ms=1459`，`first_pts=25.667` |
| 7 選單開啟時 | PASS | `key Right ignored (menu open)`、`key Left ignored (menu open)` |
| 8 `test-play 30` | PASS | rc=0，`dropped=0 (0.00%)`，`p95|err|=0.6ms`，`nonmono=0` |

- 觀察：條件 1 用現行 REQ-PLAY-020 的門檻（fragment 開頭 ≤ 1000 ms）時，2 筆超過：第 1 次 500.0 是 1112 ms，第 2 次 300.0 是 1115 ms。和 `docs/qa/G6-SEEK.md` 條件 1 是同一個問題。

原始資料：`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/rc022/`（本機，沒有 commit）。
