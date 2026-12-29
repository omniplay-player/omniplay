# DEF-YT-BAR-TITLE 合併後的驗收 5（qa）

- issue：#1207。PR #1209，合併 commit `7c82af21`。
- 測試的版本：主 tree `7c82af21` 的 build，`/var/tmp/omniplay-build/qa/pc-7c82af21/bin`（決定 264）。`--version` 印 `0.28.0 (unknown)`，這是 git archive 建置的正常輸出。
- 日期：2026-12-29。
- 環境：用 `tools/headless.sh` 執行 `browse --fake tests/fixtures/browse`。
- 視窗 1920x1080，設 `NFVIEW_UI_LAYOUT=1`，HOME 與 XDG 目錄都是暫時的。
- 假資料，不連 YouTube。
- 截圖只存在 scratchpad，不進 repo。
- 沒有使用帳號、租約與 cookie。

## 結論：PASS

| 項目 | 結果 |
|---|---|
| 首頁的一般影片：控制列中間是影片標題 | 通過 |
| 觀看頁（從展開卡按「展開」）：控制列中間是影片標題 | 通過 |

## 1. 首頁播放（展開卡）

- 操作：點 YouTube，焦點移到第 2 張卡片，按 `Enter`。
- log：`player overlay open service=youtube`，`player overlay size=card rect=24,104,1152x793`。
- 截圖：控制列中間的文字是「三十分鐘做完的夜市小吃」，與卡片標題相同。畫面上沒有「YouTube」。

## 2. 觀看頁

- 操作：同上，接著在展開卡按「展開」（`tap=59,787`）。
- log：`youtube watch open via=expand`。
- 截圖：控制列中間的文字是「三十分鐘做完的夜市小吃」，與卡片標題相同。
- 控制列 2 秒後自動隱藏，所以截圖要在展開後 0.7 s 內取得。

## 3. 注意

- 這一輪只用 `browse --fake`。沒有檢查 `yt-play`（後備，應為「YouTube」）與 Netflix 的控制列。這兩項由 issue 的 cargo test（驗收 2、3）涵蓋。
