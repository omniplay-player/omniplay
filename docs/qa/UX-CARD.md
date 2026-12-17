# qa 報告：UX-CARD 驗收 5（Netflix 帳號實測）

- **Issue：** #298（PR #300）
- **合併 commit：** `ffabd34`。執行檔：main `e0f5dc5` 的 release build，用 `git archive` 取出後 build，30948016 bytes（和 platform 報告的大小相同）。
- **日期：** 2026-12-17
- **方式：** Netflix 租約（lead 發）。`nflease.py run -- tools/headless.sh <執行檔> browse` 開 1 次，設 `NFVIEW_UI_LAYOUT=1` 與 `OMNIPLAY_NO_AUDIO=1`。按鍵腳本讓滑鼠在首頁各排的第 1～5 張卡片上各停 1.6 秒，再按 2 次下方向鍵，重複 4 輪，之後按 `q`。沒有按播放。
- **截圖：** 沒有截圖（lead 決定：畫面有服務的內容）。只用 log 判讀。

## 結果：PASS（季、集數、分鐘數的值沒有驗證）

| 項目 | 結果 |
|---|---|
| 「繼續觀看」排的批次讀取 | `page=home ready` 時 `card current request service=netflix why=row ids=18`，259 ms 後 `card current ready ... ids=18 found=18`。這 1 排（row 1）展開 5 張，沒有再送請求 |
| 其他排的影集卡片 | `why=card ids=1` 27 次，`ready ... found=1` 27 次，`card current failed` 0 行。每次 206～255 ms |
| 展開 | `card open full` 35 次：`progress=true episode=true` 30 次，`progress=true episode=false` 1 次（「繼續觀看」第 1 張，首頁資料有進度 11.1%），`progress=false episode=false` 4 次 |
| 停留時間 | `card open start` 的 `wait_ms` 是 400 或 401。到完全展開 700～717 ms |
| 收回 | `card close` 35 次，都是 `via=leave` |
| 測試影集 81697769 | row 5 第 1 張。`progress=true episode=true`，沒有再送請求（快取） |
| 首頁讀取次數 | 讀 1 次 `current` 的批次與 27 次單張，沒有重複讀同一部 |
| license | `license ok` 0 行，`license released` 0 行。log 沒有 `panic` |

- `current` 的真實回應可以解析：28 次請求都是 `found=` 等於 `ids=`，展開的影集卡片都有進度與集資訊。
- 季、集數與「已看/總長」的分鐘數只畫在畫面，log 沒有記值。測試影集的目前集（qa 之前播過第 8 集約 58 秒）沒有對照，記「沒有驗證」。
- `progress=false` 的 4 張，`current` 有回應（`found=1`），但沒有進度。這 4 張畫面上沒有進度條是否正確，log 讀不出來，記「沒有驗證」。

## 原始資料

- qa scratchpad 的 `card/nf.log`（只留 `[browse]`、`[ui]`、`[catalog]` 等行），本機，沒有 commit。
- Netflix 租約在 18:14 歸還。
