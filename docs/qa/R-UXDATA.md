# qa 報告：R-UXDATA（研究文件）

- **Issue／PR：** issue #138，PR #148（合併 commit `0ec361e`，研究任務，`--force` 合併）
- **對象：** `docs/ux-flow/research.md`（304 行）。只有文件，沒有程式。
- **日期：** 2026-12-15
- **做法：** 只讀文件。沒有對服務送請求，沒有播放。
- **結論：** PASS（文件檢查）。第 7 節「qa 待確認」10 項由 lead 另外安排租約，本報告不含。

## 結果

| 項目 | 結果 | 證據 |
|---|---|---|
| 引用 obs 的行號與內容 | PASS | 文件引用 `docs/qa/R-UXDATA-obs.md`（e3b8aac）共 26 處。qa 逐處對照 e3b8aac 的同一行：26 處的行號都對，欄位名稱、秒數、請求名稱都和 obs 相同 |
| 推論有標明 | PASS | 沒有觀察過的內容都寫成「推定」「可能」「待 qa 確認」。例如：片頭在 manifest（第 1 節）、「略過介紹」可能是前情提要（第 1 節）、排名排可能有 2 排（第 6 節） |
| 文件寫法 | PASS | `sttc_lint.mjs`：`0 finding(s)` |
| 登入資料與個人資料 | PASS | `NetflixId`、`SecureNetflixId`、`cookie=`、`authorization:`、`bearer `、`token=`、email 格式：0 筆。含設定檔名稱的排名沒有寫出（第 7 節第 9 項照 obs 第 170 行處理） |

## 對照的重點

- 第 1 節：`PlayerMetadataData` 的 4 個欄位（obs 111）、片頭來源不明（obs 117）、第 2 集 5.9 秒的「略過介紹」（obs 119）。
- 第 2 節：`nextEpisodeTrackId`（obs 112）、`seamlessCountdownSeconds` 與 `seamlessStart`（obs 132）、postplay 在播放後 2.7 秒送出（obs 115）、按鈕在 3825 秒出現（obs 127）。
- 第 3 節：`DetailModal` 的演員、類型、氣氛標籤、類似內容（obs 58～63），16 個變數（obs 68）。
- 第 5 節：`AddToPlaylist`、`RemoveFromPlaylist` 的變數與回應欄位（obs 77、78），移除後重送 `DetailModal`（obs 81）。
- 第 6 節：14 張排名海報（obs 96）、`imageParamsForRankedBoxart`（obs 93）。

## 說明

- 第 2 節第 118 行「自動播放下一集會更新下一集的書籤」引用 obs 第 136 行。obs 寫的是「可能更新到 5～10 秒」，沒有確認。文件的寫法是「預期行為」，意思相同，不影響結論。
- 第 7 節的 10 項要用租約在網頁版或 omniplay 確認。lead 安排後，qa 另寫紀錄。

## 原始資料

- 對照用的 obs：scratchpad 的 `obs-e3b8aac.md`（`git show e3b8aac:docs/qa/R-UXDATA-obs.md`）。
