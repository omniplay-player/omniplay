# qa 報告：G6-SEEK-NFLOW（Netflix 實測）

- **Issue／PR：** issue #284，PR #286（合併 commit `6eaef63`）
- **版本：** platform 合併時 build 的執行檔（05:47:24，30805072 bytes，和 platform 報告的大小相同），05:54 複製到 qa 的 scratchpad。sha256 開頭 `3b2e2118631eb7fa`。main 的 `src` 和 `6eaef63` 相同。
- **日期：** 2026-12-17 05:55:26～05:56:53
- **租約：** Netflix 主租約 `G6-SEEK-NFLOW`，06:07:57 歸還（lead 核准，計畫 `wt/lead-build/qa-nflow-plan.md`，回覆 `qa-nflow-reply.md`）。同一個租約另做 DEF-NEXT-START-POS 第 5 節（`docs/qa/DEF-NEXT-START-POS.md`）。
- **其他程序：** 使用者的 `omniplay-dev browse`（PID 44082）執行中。照決定 107 第 6 項記錄，沒有停止它。
- **判定：** PASS（`docs/triage/G6-SEEK-NFLOW.md` 第 7 節：`lowres=on`，沒有解碼錯誤）。

## 指令

```
NFVIEW_SEEK_TRACE=1 NFVIEW_UI_SCRIPT='20:seek=600;40:seek=120;60:key=space;62:seek=300;70:key=space;80:key=q' \
  tools/nflease.py run -- tools/headless.sh <執行檔> play 81205851
```

- 片子 81205851：G6-SEEK-FIX2 的 Netflix 回歸用過（2026-12-15，`reason=notrack`）。
- 播放中跳轉 2 次（600 秒、120 秒），暫停中跳轉 1 次（300 秒），第 80 秒按 `Q`。結束碼 0。
- log 寫檔前過濾網址與 16 進位 id。lead 的回覆：服務內容不截圖。

## 結果（第 7 節第 1～7 項）

| 項目 | 結果 |
|---|---|
| 1 高度清單 | `[nfsource] video streams: h264 heights [270, 342, 432, 540, 720, 1080], chosen 1080` |
| 2 key 的數量 | `license ok: 2 usable key(s)` |
| 3 開頭的 `seek lowres:` | `768x432 file for the first fragment after a seek (main 1920x1080); key check after the license` |
| 4 license 之後 | `seek lowres: key of the low-resolution file usable`。沒有 `reason=nokey` |
| 7 結束 | `license released`，`release_ms=368`。E123、`LEASE WARN`：0 行 |

### 第 5 項：播放中跳轉

| 目標 | `seek lowres` | 第 1 張畫面 | `v_bytes` | `seek done` | `lowres end` |
|---|---|---|---|---|---|
| 600 秒 | `on generation 1`，432p 的片段 219 | `latency=139ms`，解碼器 768x432 | 37497 | `frame_ms=139 resume_ms=219` | `back to 1920x1080 at pts=600.266s, 166.5 ms after the seek` |
| 120 秒 | `on generation 2`，432p 的片段 49 | `latency=111ms`，解碼器 768x432 | 144560 | `frame_ms=111 resume_ms=161` | `back to 1920x1080 at pts=121.413s, 1263.1 ms after the seek` |

- `frames: shown=1637 dropped=0`，`decode_errors=0`。`decoder reset` 0 行，`panic` 0 行。

### 第 6 項：暫停中跳轉

- 第 60 秒暫停，第 62 秒跳到 300 秒。
- `seek lowres=on generation 3`，432p 的片段 103。`v_bytes=144367`。`seek done target=300.000 first_pts=300.008 frame_ms=102`。
- `seek refine: paused on the low-resolution frame, main file at 300.000s (generation 4)`，`seek lowres=off reason=refine generation 4`。
- `seek refine generation 4: 1920x1080 at pts=300.008s after 397.9 ms`。暫停中的畫面換成 1920x1080。
- 第 70 秒恢復播放，`play via=space pos=300.000s`。

### 和 G6-SEEK-FIX2 的 Netflix 回歸比較

同一部片。2026-12-15 的資料在 qa scratchpad 的 `g6nf/s1.log`（`reason=notrack`，只用 1920x1080 的主檔）。

| 目標 | 2026-12-15 `v_bytes` | 2026-12-15 `frame_ms` | 本次 `v_bytes` | 本次 `frame_ms` |
|---|---|---|---|---|
| 600 秒（播放中） | 789642 | 595 | 37497 | 139 |
| 300 秒（2026-12-15 是播放中，本次是暫停中） | 2944124 | 1240 | 144367 | 102 |

- 第 1 個片段改用 432p 的檔，大小是原本的 5% 左右。`frame_ms` 都小於 140 ms。
- 2 次的時段與負載不同，數值只當參考。

## 沒有驗證的項目

- 驗收 1～4（單元測試、clippy、regress）：以 platform 的結果為準（`docs/test-reports/G6-SEEK-NFLOW.md`：lib 727 passed，`summary pass=16 diff=0`）。
- 其他片子：只播 1 部。

## 原始資料

- qa scratchpad 的 `nflow/a.sh`、`nflow/a.log`、`nflow/a.out`（過濾後，本機，沒有 commit）。

## v0.5.0-rc.1 重測

- **版本：** v0.5.0-rc.1（`0121c5a4`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `af6eb69ae0a11b30`）
- **判定：** PASS（不用帳號的範圍，帳號實測另記）。每個腳本的第 1 次在高負載下偏慢，見下方「異常」
- **日期：** 2026-12-17 23:38～23:40
- **執行環境：** 每次新的暫時 HOME 與 XDG_*，主 tree 的 tools/headless.sh，`OMNIPLAY_NO_AUDIO=1`。`NFVIEW_SEEK_TRACE=1`，公開測試內容 Sintel。負載（loadavg 1 分鐘）：驗收 2 是 65.85～67.77 與 66.90～61.61，驗收 3 是 62.52～47.25 與 41.13～42.76（16 核）

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| 1 `video_alternates` 只有較低的 H.264 | PASS | 引用 rc 的 `cargo test`（`docs/releases/v0.5.0-rc.1.log`）：`nfsource::tests::video_alternates_lower_h264_same_drm ... ok`、`nfsource::tests::source_from_title ... ok` |
| 1 暫停中跳轉的 refine 世代 | PASS | `engine::tests::refine_after_a_paused_lowres_seek ... ok` |
| 2 暫停中（12 秒前）有 refine | PASS | 第 2 次：`seek refine generation 2: 1920x818 at pts=400.000s after 1966.5 ms` 在 `[seek] t=12.007 action=play` 之前。第 1 次也有（`after 3017.4 ms`） |
| 2 `target=400.000` 的 `frame_ms` 同等級（PR 501 ms） | PASS（第 2 次） | 第 2 次 `frame_ms=545`（`v_locate=29.3`）。第 1 次 `frame_ms=2346`（`v_locate=1734.8`），見異常 |
| 2 恢復播放後沒有 854x364 的畫面 | PASS | 2 次都沒有 `lowres end` 行。854x364 的解碼器只在 generation 1（暫停中）與 generation 3（播放中跳到 96 s）出現 |
| 2 播放中跳到 96 s | PASS | 第 2 次 `frame_ms=503 resume_ms=503`，第 1 次 `frame_ms=501 resume_ms=501` |
| 3 條件 1：播放中跳轉 `resume_ms` ≤ 1000 | PASS（第 2 次） | 第 2 次 `resume_ms` 506、585。第 1 次 1757、586，見異常 |
| 3 條件 2：暫停中跳轉 `frame_ms` ≤ 1000 | PASS（第 2 次） | 第 2 次 716 s `frame_ms=795`，300 s `frame_ms=585`。第 1 次 716 s `superseded=1`，300 s `frame_ms=1339`，見異常 |
| 3 條件 3：每次跳轉用低解析度軌，refine 取代 | PASS（第 2 次） | 第 2 次 generation 1、2、3、5 都有 `seek lowres=on`。播放中 2 次都有 `lowres end … back to 1920x818`。暫停中 generation 4 的 refine 被跳到 300 s 取代，最後 `seek refine generation 6: 1920x818 at pts=300.000s after 1464.1 ms` |
| 畫面與結束 | PASS | 第 2 次：驗收 2 `frames: shown=230 dropped=0`，驗收 3 `frames: shown=528 dropped=0`。4 次都是 `cdm: nonmono=0 decode_errors=0`、`exit=0`，`panic` 0 行 |
| 全部測試 | PASS | 引用 rc 的 `cargo test`（`docs/releases/v0.5.0-rc.1.log`）：lib `test result: ok. 811 passed; 0 failed; 4 ignored`，`omniplay` 執行檔 `24 passed; 0 failed` |

指令：

```
tools/headless.sh ~/.local/bin/omniplay-rc test-seek '3:pause;4:seek=400;12:play;18:seek=96;22:quit'
tools/headless.sh ~/.local/bin/omniplay-rc test-seek '3:seek=400;10:seek=96;16:pause;17:seek=716;18:seek=300;21:play;30:quit'
```

### 異常（第 1 次，負載 62～68）

- 驗收 2 第 1 次：`frame_ms=2346`。`[seek-trace]` 的 `v_locate=1734.8`，時間花在找片段的位置，不在解碼（`v_dec` 到 `v_frame` 是 17.3 ms）。
- 驗收 3 第 1 次：t=3 跳到 400 s 時 license 還沒好，`seek lowres=off reason=nolicense generation 1`，用主檔，`frame_ms=1757 resume_ms=1757`（`v_req=1110.5`）。跳到 716 s 的第 1 張畫面還沒出現，t=18 就跳到 300 s，所以 716 s 是 `superseded=1`。300 s 的 `frame_ms=1339`。
- 2 次重跑（負載 41～67）都和合併時的結果同等級。判讀：第 1 次的差異來自網路與負載 **[不確定]**，不是 rc 的回歸。qa 的判定：rc 判 PASS。2 次重跑都符合條件，第 1 次的偏慢出現在找片段位置與等 license，不在這次改的低解析度軌路徑。第 1 次的數字照實記錄。

### 帳號實測，qa 另做

- Netflix 的低解析度軌與 refine（`docs/triage/G6-SEEK-NFLOW.md` 第 7 節）：要 Netflix 帳號與 lead 發的租約，片子 81205851，看 `[nfsource] video streams:`、`seek refine generation N`、`reason=refine`、`license released`。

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
- **判定：** Netflix 的低解析度軌與 refine PASS。

| 項目 | 判定 | 證據 |
|---|---|---|
| `[nfsource] video streams:` | PASS | `h264 heights [270, 342, 432, 540, 720, 1080], chosen 1080` |
| 播放中跳轉用低解析度軌 | PASS | 600、1200、300 秒 3 次都是 `seek lowres=on`（432p）。`frame_ms` 235、222、334。之後 `seek lowres end ... back to 1920x1080` |
| 暫停中跳轉與 refine | PASS | t=65 暫停，t=67 跳到 900：`seek refine: paused on the low-resolution frame, main file at 900.000s (generation 5)`，`seek lowres=off reason=refine generation 5`，`seek refine generation 5: 1920x1080 at pts=900.024s after 1363.3 ms`。`frame_ms=187` |
| 結束 | PASS | `[events] stop position=922 ok`，`license released`，`finish: waited 0 ms for the last events` |

## v0.5.0-rc.3

- **版本：** v0.5.0-rc.3（`d5867fa3`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `d65df4a29211b955`）
- **判定：** 引用上一節 v0.5.0-rc.2 的結果。
- **日期：** 2026-12-18
- **理由：** rc.2 到 rc.3 只多 1 個 commit `d5867fa3`（DEF-BACK-SHRINK）。它只改 `src/ui.rs`（視窗最大化時不拖動）與 `docs/usage.md`（1 行）。照 `handoff/RC-v0.5.0-pm.md` 第 12 節，沒有重跑。
- **rc.3 的 `cargo test`：** `docs/releases/v0.5.0-rc.3.log`，lib `813 passed; 0 failed; 4 ignored`，`omniplay` 執行檔 24 passed。
