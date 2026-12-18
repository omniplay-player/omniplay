# 使用者回報：播放中按 Esc 或 Q 返回，視窗縮小（2026-12-18）

- 使用者原話：「esc/q 反回，畫面會縮小」。
- 執行檔：`omniplay-dev` `6825803`（12-17 03:03 的 build，PID 44082），`browse` 播 Netflix。返回後 log 是 `page=details ready`。
- 還不知道：播放時是不是全螢幕；「縮小」是視窗變小，還是畫面內容（版面）變小。
- main（`5b5b68b2`）有沒有同樣的問題，還沒確認。

## lead 的安排

1. pm 登錄缺陷（暫名 DEF-BACK-SHRINK），版本與順序由 pm 定。
2. triage 用公開測試內容與假資料重現，在 main 與 `6825803` 各做 1 次，視窗模式與全螢幕各 1 次：
   - `browse --fake tests/fixtures/browse` 開詳細頁、播放（假資料的播放路徑或 `test-play`），按 `Esc` 與 `Q` 返回。
   - 比較返回前後的視窗內部大小（`NFVIEW_UI_LAYOUT=1` 的 `[ui] layout` 行，或 `OMNIPLAY_WINDOW_SIZE` 起始大小）。
   - 一律 `tools/headless.sh`，暫時的 `HOME` 與 3 個 XDG 變數。不播 Netflix。
3. triage 找根因（例如播放器離開全螢幕或換頁時把視窗設回預設大小），寫在 `docs/triage/DEF-BACK-SHRINK.md`，交 lead 派工。

## 使用者補充（2026-12-18）

- 縮小的是**整個視窗**，不是版面或字。
- 播放時是不是全螢幕：還沒回答。triage 視窗模式與全螢幕都要試。
