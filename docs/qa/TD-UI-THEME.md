# qa 報告：TD-UI-THEME

- **Issue：** #303（PR #308）
- **合併 commit：** `b7584e5`。改前：`b7584e5^1`。
- **日期：** 2026-12-17
- **執行檔：** 用 `git archive` 取出後 build。改後是 `b7584e5`。改前用 `6a0f7a3` 的 build：`git diff 6a0f7a3 b7584e5^1 -- src Cargo.toml Cargo.lock` 是空的，原始碼和改前相同。
- **方式：** 只用假資料（`browse --fake tests/fixtures/browse`）與 Sintel（`test-play`）。用主 tree 的 `tools/headless.sh`，暫時的 `HOME` 與 `XDG_*`，`OMNIPLAY_NO_AUDIO=1`。不送服務的請求。截圖只在 qa scratchpad。

## 結果：PASS

| 驗收 | 指令或步驟 | 結果 |
|---|---|---|
| 2 顏色常數 | `rg -n 'Color32::from_' src --glob '!theme.rs'`（主 tree，`9bebec6`） | 0 行，exit 1 |
| 3 `1248x591` | `OMNIPLAY_WINDOW_SIZE=1248x591 browse --fake` | `[ui] window inner=1248x591 ppp=1`，截圖 1248x591 |
| 3 `1888x951` | 同上，`1888x951` | `[ui] window inner=1888x951 ppp=1`，截圖 1888x951 |
| 3 `abc` | 同上，`abc` | `[ui] window size: invalid abc`，`[ui] window inner=1280x720 ppp=1`，截圖 1280x720 |
| 3 `test-play` | `OMNIPLAY_WINDOW_SIZE=1248x591 test-play 10` | `[ui] window inner=1248x591 ppp=1` |
| 4 設定檔畫面 | 改前改後同一個腳本，`magick compare -metric AE` | 0 |
| 4 首頁 | 同上 | 0 |
| 4 詳細頁 | 同上（`page=details open id=81014`） | 0 |
| 4 展開的卡片 | 同上（`card open full row=1 col=0 id=81014`） | 0 |
| 4 音軌與字幕面板 | `test-play 20`，暫停後開面板 | 2 個像素各差 1 級（`#010101`），在 (12,665) 與 (13,667) |
| 4 播放控制列 | `test-play 20`，暫停後滑鼠移到下方 | 同上 2 個像素 |
| log | 10 次執行 | 結束碼都是 0。`panic` 0 行 |

- 面板與控制列的 2 個像素在進度條的左端。改前暫停在 `pos=1.355s`，改後暫停在 `pos=1.359s`，進度條填滿的邊緣差 4 ms。這是暫停時間不同造成的，不是常數改變。其他像素都相同。
- 截圖的時間點和 platform 不同（platform 用跳到 60 秒後的畫面），結果一致：控制列的顏色與位置沒有改變。

## 原始資料

- qa scratchpad 的 `theme/run.sh` 與各次的 log（本機，沒有 commit）。截圖驗收後已刪除。
