# DEF-BACK-SHRINK：播放中按 Esc 或 Q 返回，視窗縮小

- 日期：2026-12-18
- 交接單：`handoff/USER-BACK-SHRINK.md`（lead 安排第 2、3 點，使用者補充：縮小的是整個視窗）
- 範圍：讀程式、使用者執行中的 `omniplay-dev browse`（PID 44082，`6825803`）的 pane 輸出（照硬界線過濾），用假資料與 Sintel 重現。沒有播 Netflix，沒有讀登入資料。

## 1. 結論

- **Esc 與 Q 本身不改視窗大小。** 2 個執行檔、Wayland 與 X11、4 種返回方式、一般視窗與最大化視窗，共 42 次，返回後的大小都和播放前相同（第 2 節）。
- **根因：使用者在播放中拖動影片畫面，KWin 把最大化的視窗還原成 1280x720。** 使用者的 log 有這個順序（第 3 節）：
  1. 視窗最大化（1920x1052）。雙擊離開全螢幕。
  2. 0.49 秒後 `window drag start`（REQ-PLAY-044 的拖動視窗）。
  3. 80 ms 後視窗變成 1280x720（omniplay 的起始大小）。KWin 拖動最大化的視窗時，先取消最大化。
  4. 1 秒後雙擊回到全螢幕。全螢幕蓋住了縮小的結果。
- 之後按 Esc 或 Q 離開全螢幕，視窗回到全螢幕前的 1280x720。使用者看到的是「按 Esc 或 Q 返回後縮小」。
- 用假資料模擬第 3 步（程式取消最大化），重現使用者的現象：Esc 與 Q 都從 1920x1052 變成 1280x720（第 2.3 節）。
- 無頭 KWin 沒有真的指標，所以拖動本身不會移動或還原視窗（第 2.4 節）。第 3 步的證據只有使用者的 log。
- REQ-PLAY-044 寫「視窗最大化時的行為由視窗系統決定，不在驗收範圍」。所以程式照需求動作。修正要先改需求（第 4 節）。

## 2. 重現

環境：主 tree 的 `tools/headless.sh`（1920x1080）。每次用新的暫時 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME`。`OMNIPLAY_NO_AUDIO=1`、`NFVIEW_UI_LAYOUT=1`。`browse --fake tests/fixtures/browse`：選設定檔、開詳細頁、播放假資料的 Sintel、返回。大小用 `NFVIEW_UI_SCRIPT` 的 `shot=` 截圖的像素大小。

執行檔：

| 名稱 | commit | 說明 |
|---|---|---|
| main | `edeadcb7`（含 `5b5b68b2`） | |
| user | `6825803`（舊歷史，新歷史的 `fc62a9ea`） | 使用者執行中的版本 |
| diag | main 加 2 個腳本動作 | `maximize=<on\|off>`（送 `ViewportCommand::Maximized`）、`winsize`（印大小、`maximized`、`fullscreen`）。只在 scratchpad 編譯，沒有 commit |

### 2.1 一般視窗（main 與 user，32 次）

返回方式有 4 種：

- W：視窗模式按 `Q`。
- WE：視窗模式按 `Esc`。
- F：`F` 進全螢幕，`Esc` 2 次。
- FQ：`F` 進全螢幕，按 `Q`。

每種在 Wayland 與 X11 各做 2 次：起始大小 1280x720，和腳本 `size=1600,900` 改成 1600x900 之後。

| 執行檔 | 後端 | 起始 1280x720：返回後 | 起始 1600x900：返回後 |
|---|---|---|---|
| main | Wayland | W、WE、F、FQ 都是 1280x720 | 都是 1600x900 |
| main | X11 | 都是 1280x720 | 都是 1600x900 |
| user | Wayland | 都是 1280x720 | 都是 1600x900 |
| user | X11 | 都是 1280x720 | 都是 1600x900 |

全螢幕的截圖都是 1920x1080。返回後都是 `page=details back from play`。

### 2.2 最大化的視窗（diag，10 次）

腳本先 `maximize=on`。播放前是 1920x1052、`maximized=Some(true)`。

| 返回方式 | Wayland 返回後 | X11 返回後 |
|---|---|---|
| W | 1920x1052，最大化 | 1920x1052，最大化 |
| WE | 1920x1052，最大化 | 1920x1052，最大化 |
| F | 1920x1052，最大化 | 1920x1052，最大化 |
| FQ | 1920x1052，最大化 | 1920x1052，最大化。log 有 `restore after close done inner=1920x1052+0+28 saved=1920x1052+0+28` |
| FF（`F` 2 次再 `Q`） | 1920x1052，最大化 | 1920x1052，最大化 |

### 2.3 模擬拖動的結果（diag，Wayland，2 次）

播放中的步驟：

1. `F` 進全螢幕，再按 `F` 離開。
2. `maximize=off`。這一步代替 KWin 因拖動取消最大化。
3. `F` 再進全螢幕，再返回。

| 返回方式 | 取消最大化後 | 全螢幕中 | 返回後 |
|---|---|---|---|
| `Q` | 1280x720 | 1920x1080，`maximized=Some(false)` | 1280x720 |
| `Esc` 2 次 | 1280x720 | 1920x1080，`maximized=Some(false)` | 離開全螢幕時 1280x720，返回後 1280x720 |

### 2.4 拖動本身（diag，Wayland 與 X11，各 1 次）

最大化、視窗模式播放，腳本 `press=900,500`、移動 100 px、`release`。log 有 `window drag start`，但視窗仍是 1920x1052、最大化。無頭 KWin 沒有真的指標裝置，不處理移動要求。所以這個步驟要在使用者桌面驗證（第 4 節驗收 3）。

## 3. 使用者的 log

來源：pane `w1A:pBV`（`omniplay-dev browse`，PID 44082，2026-12-17 03:03:43 啟動）。只取全螢幕、大小、拖動的行。pane 只保留最後約 530 行，回報那次按 Esc 或 Q 的行已經不在。

```
[ui] t=84.975 fullscreen=true via=F ... inner=? outer=?
[ui] t=85.334 fullscreen=false via=F ...
[ui] t=85.351 geometry fs=false size=1920x1052 inner=? outer=?
...
[ui] t=202.553 fullscreen=false via=double-click latency=32.4ms inner=? outer=?
[ui] t=202.582 geometry fs=false size=1920x1052 inner=? outer=?
[ui] t=203.044 window drag start
[ui] t=203.124 geometry fs=false size=1280x720 inner=? outer=?
[ui] t=204.125 fullscreen=true via=double-click latency=22.6ms inner=? outer=?
[ui] t=204.141 geometry fs=true size=1920x1080 inner=? outer=?
```

- `inner=? outer=?`：原生 Wayland（X11 有位置）。所以 X11 的 `FsRestore`（`src/ui.rs` 2135 行）不是原因。
- 離開全螢幕後是 1920x1052：視窗是最大化的（1920x1080 減去面板 28 px）。
- 拖動後 80 ms 變成 1280x720，沒有其他改大小的指令。程式改視窗大小的地方只有 3 個：`FsRestore`（X11）、全螢幕切換、browse 腳本的 `size=`。這一段都沒有用到。
- 拖動在雙擊後 0.49 秒。使用者很可能想再雙擊回到全螢幕，按下時滑鼠移動超過 6 px，變成拖動。**[不確定]**

## 4. 修正交接單：DEF-BACK-SHRINK

**前提（需求）：** REQ-PLAY-044 現在寫「視窗最大化時的行為由視窗系統決定，不在驗收範圍」。sa 改成下面 2 句，並加驗收 (g)：
   - 「視窗最大化時不拖動，按下並移動不做事。」
   - 「沒有超過門檻就放開，照 REQ-PLAY-011 與 REQ-PLAY-040。」拖動是使用者指定的功能（2026-12-16），pm 判斷是否要先問使用者。

**Background:** 第 1、3 節。使用者在播放中拖動最大化的視窗，KWin 取消最大化並還原成 1280x720。全螢幕蓋住這個結果，使用者在按 Esc 或 Q 返回時才看到。

**Scope:** `src/ui.rs`（`PointerFrame`、`pointer_frame`、`VideoPointer::step`、test-play 的腳本、測試）。

**Steps:**

1. `PointerFrame` 加 `maximized: bool`。`pointer_frame`（1803 行）用 `i.viewport().maximized.unwrap_or(false)` 填入。
2. `VideoPointer::step`（1767 行）：`can_drag` 加上 `!f.maximized`。
3. 最大化時超過門檻：不送 `StartDrag`，不算點一下，也不算雙擊的其中 1 下（和拖動相同）。印 1 行 `[ui] t=<t> window drag skipped (maximized)`，每次按下最多 1 行。
4. test-play 的 `NFVIEW_UI_SCRIPT`（1020 行起）加 `maximize=<on|off>`：送 `ViewportCommand::Maximized`。用於驗收 2。
5. 不改全螢幕、返回、`FsRestore` 的程式。

**Acceptance Criteria:**

1. `cargo test`：
   - 新測試 `windrag_g_no_drag_when_maximized`：最大化時按下、移動 7 px：沒有 `StartDrag`，沒有點一下。放開後在雙擊時間內做 1 次 (a)：不切換全螢幕。
   - 現有 `windrag_*` 測試都通過。
2. `tools/headless.sh`（Wayland 與 X11 各 1 次）：`test-play 30`，`NFVIEW_UI_SCRIPT='2:maximize=on;4:drag=400,200,100,0;8:tap=400,200;10:key=space;14:key=q'`。
   - log 沒有 `window drag start`，有 1 行 `window drag skipped (maximized)`。
   - `t=8` 之後有 `pause via=click`，`t=10` 有 `play via=space`。
   - 同一指令不加 `2:maximize=on`：照舊有 `window drag start`（REQ-PLAY-044 不變）。
3. 使用者桌面（Wayland，`omniplay-rc`）：視窗最大化，播放，在影片畫面按住拖動。視窗不移動、不縮小。按 Esc 或 Q 返回後仍是最大化。不是最大化時拖動照舊移動視窗。

**一行試播：**

```
cargo test --release --lib ui::tests::windrag
```

## 5. 其他

- 使用者回報時的執行檔 `6825803` 已有 UX-WINDRAG（`window drag start`）。main 的行為相同。
- diag 執行檔、腳本與截圖在 triage 的 scratchpad：`bs/`（本機，沒有 commit）。
