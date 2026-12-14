**版本：** 0.1.0
**目標任務：** G2-AUDIO G4-SUBS DEF-EXIT-SEGV DEF-CTRLC-UAF DEF-CDM-EARLY-DESTROY G3-VIDEO G3-SYNC G4-RENDER G4-FONTMEM G5 G5-FIX
**排除：** —

## v0.1.0 範圍

用 `nfview test-play` 在 GUI 播放 Sintel 測試內容：影音同步、字幕、控制列。

不含：切換音軌（REQ-PLAY-060、061）與左右方向鍵跳 10 秒，移到 0.2.0 的 G6（lead 決定 17）。切換音軌要從目前位置下載另一條音軌，需要 G6 的 sidx 索引與 Range 下載。

- G2-AUDIO、G4-SUBS、DEF-EXIT-SEGV 已合併到 main。切線時一定會在 release 分支上，所以列為目標任務。qa 要用 rc 執行檔重新實測。DEF-EXIT-SEGV 修的是 `nfplay` 結束時的崩潰。
- DEF-CTRLC-UAF 預計在切線前合併，所以列進本版（lead 決定 9）。只影響 `nfplay` CLI。本版依驗收條件 3（test-play 連按 2 次 Ctrl-C）判定，Netflix 條件 1、2 在 G7 測。
- DEF-CDM-EARLY-DESTROY 列進本版（lead 決定 10）：G3-SYNC 與 nfplay 的 setup 失敗路徑都會碰到。已合併（995d6d0）。
- G4-FONTMEM 列進本版（lead 決定 14）：字型改用 mmap，避免 G5 接上字幕後 PSS 超過 REQ-PLAY-100 的 300 MiB。
- G5-FIX 列進本版（lead 決定 20）：修 G5 review 的 5 項建議，含 REQ-PLAY-002 的 5 秒啟動與 mp4 box 大小溢位。
- 切線條件：G5 與 G5-FIX 都已合併到 main（其他目標任務都已合併）。pm 決定等 G5-FIX 合併後才切線：G5-FIX 已經排定，先切線只會多一次 pick。

### 派工順序與風險（lead 意見 7、決定 14）

```
G3-VIDEO ─┬─> G3-SYNC ─────────────────┬─> G5 ─> G5-FIX ─> 切線
          └─> G4-RENDER ─> G4-FONTMEM ─┘
```

- G3-VIDEO 已合併（73d150d）。G3-VIDEO 合併後，G3-SYNC（swe-5）與 G4-RENDER（swe-4）同時派工。
- G3-SYNC 已合併（622323e）。G4-RENDER 已合併（1d1424a）。
- G4-FONTMEM 已合併（68f8682）：PSS 少 30～37 MiB。G5 已合併（2e9526c）。G5-FIX 已合併（a5384f8）。目標任務全部在 main 上，已通知 platform 切線。G5 等 G3-SYNC 與 G4-FONTMEM 都合併後派工。
- 效能：G3-SYNC 第一次量測通過 REQ-PLAY-100（CPU 27.5%、PSS 276 MiB）。剩餘風險是 G5 接上字幕後的 PSS，G4-FONTMEM 處理。
- 測試內容：Sintel 沒有中文字幕，只有 1 條音軌。中文字幕用 G4-RENDER 新增的 `tests/fixtures/subs/zh-Hant.vtt` 驗收。切換音軌與 Angel One 移到 G6。

## 後續版號線（規劃，切線後再寫進上方欄位）

| 版本 | 範圍 | 任務 |
|---|---|---|
| 0.2.0 | 跳轉與 Netflix 播放 | G6（含切換音軌 REQ-PLAY-060、061）、TD-FRAGSAMPLE-DUR、G7、TD-UI-REPAINT、DEF-X11-FS-POS、Q-VTT-TSMAP（G7 實測） |
| 0.3.0 | 瀏覽 | B0、B1、B2、B3、B4 |

- 瀏覽排在 0.3.0，不直接用 1.0.0。B0 研究可能判定部分功能不可行。1.0.0 等 0.3.0 驗收後再決定。
- 每條版號線切線後，pm 把 `**版本：**` 改成下一個 MINOR，並更新 `**目標任務：**`。
