**版本：** 0.2.0
**目標任務：** G6-INDEX TD-AUDIO-STATS G6-SEEK G6-SEEK-FIX G6-UI G6-UI-FIX G7-NET G7-NET2 G7-NET3 TD-UI-REPAINT DEF-X11-FS-POS TD-X11-FS-RAPID G7-PLAY G7-SUBS G7-SUBS-FIX G7-AV
**排除：** B0 B1 B2 B3 B-INJECT TD-AUDIO-SWITCH-GAP B4

## v0.2.0 範圍

跳轉與 Netflix 播放：任意位置跳轉、切換音軌（REQ-PLAY-060、061，用 Angel One 驗收）、接 Netflix 播完一集，以及第二次效能量測（REQ-PLAY-101）。

- G6 拆成三段（lead 決定 25、30）：G6-INDEX 做索引與 Range 下載；G6-SEEK 在 engine 實作跳轉與切換音軌，用 `test-seek` 驗收；G6-UI 做 ui 接線（issue #14）；G6-SEEK-FIX 處理 G6-SEEK review 建議 1～7（issue #15，lead 決定 37）。G6-UI-FIX 處理 G6-UI review 建議 2、3、4，G6-SEEK-FIX 合併後開（lead 決定 40）。G6-SEEK 已合併（4b5af3d）。
- TD-FRAGSAMPLE-DUR、TD-TESTAUDIO-BOXES 由 G6-INDEX 處理，不另列目標任務。
- TD-AUDIO-STATS 列進本版（lead 決定 27）：聲音送 nfnull 後，qa 用程式內統計驗收音訊相關 REQ。它也改 `src/audio.rs`，要在 G6-SEEK 派工前合併。
- G7 拆出 G7-NET（lead 決定 29）：manifest 解析、HTTP 逾時、xid、Ctrl-C 提早安裝，不碰 engine。G7 再拆出 G7-NET2（lead 決定 34）：G7-NET review 建議 1、2、4、5。再拆出 G7-NET3（lead 決定 36）：license 取得後所有錯誤路徑都 release（E123 風險）。G7 本體等 G6-SEEK-FIX 與 G7-NET3 合併後派工（lead 決定 37）。G7 本體再拆成 G7-PLAY（issue #21，已派）與 G7 第 2 段（elst、字幕預先下載、Netflix 效能量測、Q-VTT-TSMAP，之後再派）（lead 決定 41）。字幕預先下載限制再拆成 G7-SUBS（issue #29，已派）；G7 第 2 段剩 elst／AAC priming 與 Netflix 效能量測，等 G7-PLAY 合併後派（lead 決定 44）。G7 第 2 段改名 G7-AV（issue #31，已派），目標任務的 G7 改成 G7-AV（lead 決定 45）。G7-SUBS review N1～N4 拆成 G7-SUBS-FIX（issue #33，已派）。
- TD-UI-REPAINT 列進本版：G7 的 Netflix 播放 CPU 可能接近 REQ-PLAY-101 的 40% 上限。
- G7-PLAY 的 qa Netflix 驗收含：DEF-EXIT-SEGV 條件 2、DEF-CTRLC-UAF 條件 1 與 2（Netflix 部分）、Q-VTT-TSMAP（字幕時間偏移）。原本列在 G7，G7 拆分後移到 G7-PLAY（pm 決定）。
- DEF-X11-FS-POS 已派工（issue #4，swe-15），列進目標任務：`tools/issue.py merge` 在切線前只接受目標任務。它不擋切線的話，可以在切線前移出目標任務、改列排除。TD-X11-FS-RAPID（issue #8）同理，已派工，列進目標任務。
- 排除 B0、B1、B2、B3、B-INJECT、TD-AUDIO-SWITCH-GAP、B4：目標都是 0.3.0。`issue.py merge` 在本版切線前不接受非目標任務，所以它們預計在切線後才合併；萬一用 `--force` 提前合併，切線時 release.py 會在 release 分支上 revert。還沒合併時，排除不做任何事。
- 切線條件：上方「目標任務」全部合併到 main。2026-12-14 G7-SUBS-FIX 合併（2a0a522）後，16 項全部合併，pm 已通知 platform 切線。
- 切線注意（給 platform 與 lead）：
  - `release.py` 把分支內的 `Merge branch 'main' into G7-PLAY`（5d0ee6e、3196089）列成任務 `main`。lead 決定 46：platform 切線前把 `tasks_in` 改成只看 first-parent，`main` 不再列出。不要把 `main` 加進排除：cut 會 revert 這 2 個 commit。
  - v0.1.0 還沒出正式版，`release.py` 從頭列任務，v0.2.0 的 rc 任務清單會含 v0.1.0 的 11 項。這是工具的預期行為（lead 決定 46）。v0.1.0 先出正式版，或 v0.2.0 promote 時這 11 項也要有對 v0.2.0 rc 的 qa 報告。
- B0 已 review PASS，但在排除清單上：v0.2.0 切線後才合併到 main（lead 決定 29）。

### 派工順序

```
G6-INDEX ───────┬─> G6-SEEK ─┬─> G7
TD-AUDIO-STATS ─┘             ├─> G6-UI
TD-UI-REPAINT ────────────────┘   （G6-UI 也等 TD-UI-REPAINT）
G7-NET ─────────────────────────> G7
```

- G7 需要使用者準備 Netflix cookie、測試用 title id，並同意 qa 播放 Netflix（`handoff/USER-REQUESTS.md` B 節）。G7 在 G6-SEEK 合併後派工。

## 已切線

| 版本 | 切線 | 任務 | 狀態 |
|---|---|---|---|
| 0.1.0 | `release/v0.1.0`，main `051611e` | G2-AUDIO G4-SUBS DEF-EXIT-SEGV DEF-CTRLC-UAF DEF-CDM-EARLY-DESTROY G3-VIDEO G3-SYNC G4-RENDER G4-FONTMEM G5 G5-FIX | `v0.1.0-rc.1`（`docs/releases/v0.1.0-rc.1.md`），等 qa 用 `nfview-rc`、`nfplay-rc` 實測 |

- promote 條件：11 項的 qa 報告都寫明 `**版本：** v0.1.0-rc.1`，backlog 狀態是 Done 或 Redo，changelog 有 `## v0.1.0` 段落。main 上的 qa 報告不算。
- v0.1.0 範圍：用 `nfview test-play` 在 GUI 播放 Sintel：影音同步、字幕、控制列。不含切換音軌與跳 10 秒（移到 0.2.0）。
- 切線點含 G6-INDEX 的空殼 commit（`4283323`）：`test-index` 指令只回報 not implemented。這不是任務合併，不能排除。只是測試指令，不影響播放。

## 後續版號線

| 版本 | 範圍 | 任務 |
|---|---|---|
| 0.3.0 | 瀏覽 | B0、B1、B2、B-INJECT、B3、B3-PLAY、B4、B4-WIRE、G7-RETRY、TD-AUDIO-SWITCH-GAP |

- 瀏覽排在 0.3.0，不直接用 1.0.0。B0 研究可能判定部分功能不可行。1.0.0 等 0.3.0 驗收後再決定。
- 每條版號線切線後，pm 把 `**版本：**` 改成下一個 MINOR，並更新 `**目標任務：**`。
