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
