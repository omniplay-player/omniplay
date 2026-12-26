# qa：Y-POPUP-PLAY-UI（#995，PR #997）

- 日期：2026-12-26
- 版本：main 2bf018a4（release build）
- 方法：
  - 決定 222：`yt-play aqz-KE-bpKQ 20`，已登入與未登入各 1 次。
  - 視窗操作：`tools/headless.sh` 開 `omniplay browse --fake tests/fixtures/browse`，用暫時的 HOME。
  - 用 `NFVIEW_UI_SCRIPT` 的 `drag=`、`tap=` 操作。判斷依據是 log（`NFVIEW_UI_LAYOUT=1`）與 headless 視窗的截圖。截圖不進 repo，驗收完已刪除。

## 1. 決定 222 播放檢查

| 模式 | 結束碼 | 畫格 | 丟幀 | media_bytes |
|---|---|---|---|---|
| 已登入 | 0 | 1158 | 0（0.00%） | 24965034 |
| 未登入 | 0 | 1156 | 1（0.09%） | 19574637 |

判定：通過。

## 2. 拖曳移動播放視窗

| 操作 | log | 結果 |
|---|---|---|
| 在 YouTube 播放視窗的標題列（640,20）拖曳 120,80 | `[ui] window move start` | 開始移動視窗 |
| 在標題列快速點 2 下 | `[ui] window toggle maximize`，控制列從 1280 寬變成 1920 寬，`window save screen=player state=maximized` | 視窗最大化 |

- 播放視窗的標題列有最小化、最大化、關閉 3 個按鈕，沒有返回按鈕。進度條依章節分段，時間右邊顯示目前章節名稱（「開場」）。
- 無頭 KWin 不回報視窗位置（`pos=-`），所以看不到視窗實際移到哪裡。
- lead 判定（`wt/lead-build/lead-995-qa.md`）：`window move start` 表示已經把移動交給視窗管理員，照 log 判 PASS，不在桌面實測。Windows 版沒有 YouTube 分頁（REQ-YT-060），不用確認。
- 判定：通過。

## 3. Netflix 播放

用假資料的 Netflix 片（95034003，`play service=netflix`）。

| 項目 | log | 結果 |
|---|---|---|
| 返回按鈕 | `layout ppp=1 bar=... back=30,30..74,74`，截圖左上角有返回箭頭 | 通過 |
| 雙擊全螢幕 | `fullscreen=true via=double-click`，控制列變成 1920 寬 | 通過 |
| 再雙擊離開全螢幕 | `fullscreen=false via=double-click`，控制列回到 1280 寬 | 通過 |

## 觀察（不算 FAIL）

- 同一次執行中，先把 YouTube 播放視窗最大化，再播 Netflix 片時，Netflix 的播放畫面也用最大化開啟（`window restore screen=player state=maximized source=settings`）。2 個服務共用同一組播放視窗設定。lead 判定這符合 REQ-YT-122 與 REQ-YT-141 (a)，是預期的行為，不算缺陷。
