# qa 報告：DEF-HOME-UPDATEPAGE

- **Issue：** #543（PR #544）
- **合併 commit：** `5ffbeac2`（0.19.0）。測試報告 `docs/test-reports/DEF-HOME-UPDATEPAGE.md`。
- **執行檔：** main `ac9e90d1`，用 `git archive` 取出後 build（32938776 bytes）。`ac9e90d1` 包含 `5ffbeac2`。
- **日期：** 2026-12-24
- **判定：** 這次沒有重現錯誤，所以取不到 `kind`。`UpdatePage` 的結果是 `unchanged`。

## 方式

- Netflix 租約：lead 發放，07:10～07:12。播放 1 次，用 `tools/nflease.py run -- tools/headless.sh <執行檔> browse`。
- 操作和 UX-HOME-REFRESH 的實測（06:28）相同：
  1. 在首頁「請繼續觀賞」選《德魯納酒店》（81205849），開詳細頁。
  2. 按播放，播約 35 秒。
  3. 按 `Esc`。

## 結果

- `play start position id=81205851 start_s=2829 (bookmark)`。
- `play end id=81205851 via=Esc license released report_ms=0 release_ms=366`。沒有 E123。
- 書籤：播前 2829 秒，播後 2862 秒。
- `[netflix] home progress local pos=2862 watched=0 row=moved`。
- `[netflix] page update event=exit-player result=unchanged`。只有 1 行，沒有 `kind`。
- 首頁的進度條：這部片在「請繼續觀賞」第 1 位，比例 0.648（2862/4417）。

## 和 06:28 的比較

| 時間 | 執行檔 | 結果 |
|---|---|---|
| 06:28 | v0.17.0-rc.1（`381227e2`） | `result=error`（當時沒有 `kind`） |
| 07:11 | main `ac9e90d1` | `result=unchanged` |

- 2 次的操作相同。這次的請求成功，回應沒有 `modifiedPage`。
- 06:28 的錯誤原因不明。可能是一時的錯誤，也可能和當時的首頁資料有關。只有 2 個樣本，不能判斷。

## v0.19.0-rc.4 驗收（最終 rc）

- **版本：** v0.19.0-rc.4
- **執行檔：** `omniplay-rc`，`omniplay 0.1.0 (043bc511)`。
- **租約：** RC0190-RC4-NF（Netflix，lead 核准），2026-12-24 20:07。執行 1 次 `tools/nflease.py run -- tools/headless.sh omniplay-rc browse`。
- **片子：** 《怪奇物語》第 1 季第 3 集 `80077370`。播放前的書籤 `-`，先由 qa 用命令列播 31 秒（TD-VTT-TSMAP-LOG）。這次接著 qa 自己的進度播（lead 核准）。
- **操作：** 在首頁「請繼續觀賞」第 1 張（`80057281`）開詳細頁，按播放，播約 35 秒，按 `Esc`。

### 結果

| 項目 | 結果 | 判定 |
|---|---|---|
| 播放 | `play pick season=1 episode=3 id=80077370 resume=true`，`play start position id=80077370 start_s=31 (bookmark)` | 參考 |
| 結束 | `play end id=80077370 via=Esc license released report_ms=0 release_ms=366`。沒有 E123 | PASS |
| 首頁進度 | `[netflix] home progress local pos=62 watched=0 row=moved` | 參考 |
| UpdatePage 失敗時印錯誤種類 | `[netflix] page update event=exit-player result=error kind=parse:modifiedPage.sections`。只有 1 行 | PASS |

- 這次重現了錯誤，取得 `kind`：回應的 `modifiedPage.sections` 解析失敗。原因的調查不在本任務範圍（第 1 步只到 log）。
- 第 3 集播後的書籤是 61 秒（`stop position=61`）。之後的正片實測不選這集。
- **判定：** PASS。
