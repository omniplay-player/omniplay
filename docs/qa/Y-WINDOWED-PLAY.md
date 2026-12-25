# Y-WINDOWED-PLAY 驗收（issue #889，PR #895）

- **執行檔：** main `1c8f4064` 的 release build。這個版本含 #895 的合併 `88d9d587`。比對用的舊版是 main `f10a126b`，在 #895 之前。
- **日期：** 2026-12-26
- **判定：** 有 1 個缺陷。REQ-YT-120～122 在 Wayland 上 PASS。review N1 在 XWayland 上重現，FAIL。另有 1 項 Netflix 的差異要確認（第 4 節）。

## 方式

1. 用主 tree 的 `tools/headless.sh` 執行 `browse --fake tests/fixtures/browse`，設 `NFVIEW_UI_LAYOUT=1`、`OMNIPLAY_NO_AUDIO=1`。
2. 每次用新的暫時 `HOME` 與 XDG 目錄。開始前寫入 `settings.json` 的 `window`。
3. `--fake` 的 YouTube 影片播放 Sintel，是公開測試內容。
4. 切到 YouTube，開 `vid-001` 的影片頁，按 `Enter` 播放。

## 1. REQ-YT-120：開在一般視窗

| 記住的狀態 | log | 結果 |
|---|---|---|
| 選片 normal 1280×720，沒有 `player` | `window restore screen=player state=normal service=youtube size=1280x720` | PASS |
| 選片 fullscreen，`player` normal 900×600 | `window restore screen=player state=normal service=youtube size=900x600`。結束後 `screen=browse state=fullscreen` | PASS |
| `player` maximized 900×600 | `window restore screen=player state=maximized service=youtube` | PASS |
| `player` fullscreen 1000×650 | `window restore screen=player state=normal service=youtube size=1000x650`，`player` 的 `state` 仍是 fullscreen | PASS |

## 2. REQ-YT-121：全螢幕與按鍵

| 步驟 | log | 結果 |
|---|---|---|
| 播放中按 `F` | `fullscreen=true via=F`，截圖 1920×1080 | PASS |
| 全螢幕按 `Esc` | `fullscreen=false via=Esc`，回到 1280×720。播放沒有結束 | PASS |
| 一般視窗按 `Esc` | 沒有 `play end`，播放照常 | PASS |
| 按 `Q` | `back via=Q`、`play end id=vid-001 via=Q license released` | PASS |
| 再播 1 次，按 `Backspace` | `back via=Backspace`、`play end id=vid-001 via=Backspace license released` | PASS |

- 一般視窗與全螢幕各截了 1 張 omniplay 自己的畫面（1280×720 與 1920×1080）。截圖不進 repo。
- 返回按鈕的提示文字沒有用畫面確認。

## 3. REQ-YT-122：記錄大小

| 步驟 | 結果 |
|---|---|
| YouTube 播放中改大小（腳本 `size=1000,650`） | PASS：`window save screen=player state=normal size=1000x650`，`settings.json` 的 `player` 變成 1000×650 |
| YouTube 播放中切換全螢幕 2 次 | PASS：t1 結束後 `settings.json` 只有 `browse`，沒有寫入 `player` |
| 播放中最大化 | 沒有驗：`browse` 的腳本沒有 `maximize=` 動作（`script: unknown action maximize=on`） |

- REQ-YT-122 的設計是共用 `player` 欄位。所以 YouTube 改大小以後，Disney+ 也開在 1000×650 的一般視窗（`window restore screen=player state=normal size=1000x650`）。

## 4. Netflix 與 Disney+

| 項目 | 結果 |
|---|---|
| Disney+ 一般視窗按 `Esc` | PASS：`play end … via=Esc` |
| Netflix，`player` 是 fullscreen | PASS：`window restore screen=player state=fullscreen`，開在全螢幕 |
| Netflix 全螢幕按 `Esc` | 和舊版相同：第 1 次 `fullscreen=false via=Esc`，第 2 次 `back via=Esc`、`play end … via=Esc` |

**差異：** 在 Netflix 全螢幕中按 `Esc` 以後，2 版寫入的大小不同。

| 執行檔 | 離開全螢幕後的 `window save` | 結束後的 `settings.json` 的 `player` |
|---|---|---|
| 舊版 `f10a126b` | `screen=player state=normal size=1000x650` | 1000×650（全螢幕前的大小） |
| main `1c8f4064` | `screen=player state=normal size=1280x720` | 1280×720（全螢幕的大小） |

- 2 版用同一份 `settings.json` 與同一個腳本，各跑 1 次。
- 設計文件第 4 節寫「離開全螢幕後，視窗可能短時間還是全螢幕的大小。程式等視窗回到原本的大小，才開始記錄。」Netflix 的這條路徑和這句不一致。
- 無頭顯示是 1280×720，全螢幕的大小也是 1280×720。

## 5. review N1：XWayland，播放中按 `F` 再按 `Q`

方式：`NF_HEADLESS_X11=1`。選片 normal 1280×720，`player` normal 900×600。

| 執行 | 選片畫面恢復時 | 之後的 `window save` | 結束後的 `browse` | 選片畫面的截圖 |
|---|---|---|---|---|
| x1：播放中按 `F`，再按 `Q` | `window restore screen=browse state=normal size=1280x720 pos=320,194` | `window save screen=browse state=normal size=900x600 pos=320,194` | 900×600 | 900×600 |
| x2：對照組，不按 `F`，直接按 `Q` | `window restore screen=browse state=normal size=1280x720 pos=320,194` | 沒有 | 1280×720 | 1280×720 |

- 結果：FAIL，重現了 review N1 推論的情況。
- 全螢幕中結束播放，選片畫面變成播放視窗的大小（900×600），而且寫進 `settings.json`。下次啟動也是 900×600。
- 不按 `F` 時沒有這個問題。

## 還沒做的項目

- 用真實的 YouTube 影片在一般視窗播放，檢查丟幀（platform-merge 要求）。本機負載低的時候再做，結果補進本文件。

## 記錄範圍

只用公開的測試資料，不用真實帳號，不連任何服務。截圖不進 repo。
