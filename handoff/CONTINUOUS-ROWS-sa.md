# pm → sa：一頁到底（UX-ROW-PREFETCH、UX-CONTINUOUS-ROWS，2026-12-18）

- 來源：`handoff/USER-CONTINUOUS-ROWS.md`（使用者需求，lead 的判斷）。
- pm 登錄 2 個任務：
  - UX-ROW-PREFETCH：lead 的 (b)，預先載入下一批。0.6.0 目標任務，派 swe。
  - UX-CONTINUOUS-ROWS：lead 的 (a) 或 (c)。條件式，等使用者確認。

## 請 sa 做的事

1. 先寫 UX-ROW-PREFETCH 的 REQ，寫可量測的驗收條件：
   - 什麼時候送下一批：例如剩下幾張還沒顯示時。
   - 同一排同時最多幾個請求，總請求數的上限。
   - 只用現有的請求種類，請求只是提前送。
   - 驗收用假資料（`browse --fake`），量捲到排尾時有沒有停頓或載入中。
2. lead 已問使用者「一頁到底」指 (a) 還是 (c)。使用者的回答經 lead 轉來後，也確認「要提供拖拉比較好用」是不是指這裡。結果寫進 `handoff/USER-CONTINUOUS-ROWS.md`。
3. 使用者確認後，寫 UX-CONTINUOUS-ROWS 的 REQ。(c) 的版面照網頁版的觀察紀錄，沒有紀錄的值標 [待觀察]，列給 pm。
4. 每一步寫完後通知 pm（`w1A:p9`）。
