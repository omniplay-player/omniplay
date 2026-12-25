# DEF-WINDOW-FS-SIZE 驗收（issue #909，PR #917）

- **執行檔：** main `2e44c3a6` 的 release build。這個版本含 #917。
- **日期：** 2026-12-26
- **判定：** PASS。`docs/qa/Y-WINDOWED-PLAY.md` 第 4、5 節的 2 個問題都修好了。
- **方式：** 和 `Y-WINDOWED-PLAY.md` 相同。用主 tree 的 `tools/headless.sh` 執行 `browse --fake tests/fixtures/browse`，用暫時的 `HOME` 與 XDG 目錄，開始前寫入 `settings.json` 的 `window`。

## 1. Netflix 全螢幕按 `Esc`（第 4 節重跑）

開始前：選片 normal 1280×720，`player` fullscreen 1000×650。

| 執行檔 | 離開全螢幕後的 `window save` | 結束後的 `player` |
|---|---|---|
| 舊版 `f10a126b`（第 4 節） | `size=1000x650` | 1000×650 |
| `1c8f4064`（第 4 節） | `size=1280x720` | 1280×720 |
| `2e44c3a6` | `window save screen=player state=normal size=1000x650` | 1000×650 |

- 結果：PASS。記錄的是全螢幕前的大小，和舊版相同。
- 第 2 次 `Esc` 照舊結束播放：`play end id=95145000 via=Esc license released`。

## 2. XWayland：播放中按 `F` 再按 `Q`（第 5 節重跑）

方式：`NF_HEADLESS_X11=1`。開始前：選片 normal 1280×720，`player` normal 900×600。

| 執行檔 | 選片畫面恢復後 | 結束後的 `browse` | 選片畫面的截圖 |
|---|---|---|---|
| `1c8f4064`（第 5 節） | `window save screen=browse state=normal size=900x600` | 900×600 | 900×600 |
| `2e44c3a6` | `window restore screen=browse state=normal size=1280x720 pos=320,180`，之後沒有 `window save` | 1280×720 | 1280×720 |

結果：PASS。

## 3. XWayland：`player` 是 fullscreen 1000×650 時的 YouTube

開始前：選片 normal 1280×720，`player` fullscreen 1000×650。步驟：播放，按 `F`、`Esc`、`F`，再按 `Q`。

| 步驟 | log | 結果 |
|---|---|---|
| 開始播放 | `window restore screen=player state=normal service=youtube size=1000x650`，截圖 1000×650 | PASS：一般視窗，大小照記錄 |
| 按 `F` | `fullscreen=true via=F` | PASS |
| 按 `Esc` | `fullscreen=false via=Esc`，播放沒有結束 | PASS |
| 再按 `F` 以後按 `Q` | `play end id=vid-001 via=Q license released` | PASS |
| 回到選片畫面 | `window restore screen=browse state=normal size=1280x720`，截圖 1280×720 | PASS |
| `settings.json` | `browse` 1280×720，`player` 仍是 fullscreen 1000×650 | PASS：YouTube 不改 `player` 的全螢幕狀態 |

- `fullscreen=false via=Esc` 那一行的 `inner` 印的是 `1920x1080+0+0`，是離開全螢幕那一刻的大小，之後沒有寫入記錄。

## 記錄範圍

只用公開的測試資料，不用真實帳號，不連任何服務。截圖不進 repo。
