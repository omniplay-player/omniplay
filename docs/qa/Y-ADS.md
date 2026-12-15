# qa 報告：Y-ADS

- **Issue／PR：** issue #199，PR #201（合併 commit `e88b226`）
- **版本：** main `e88b226`。研究任務，只新增 `docs/youtube/research-ads.md`。不列版本，qa 沒有 build。
- **日期：** 2026-12-15
- **範圍：** lead 在 issue #199 留言：研究不需要 qa 實測，第 9 節的 T1～T6 之後再交使用者與 qa。qa 依 issue #199 的驗收 1～3 與 review 重點檢查文件，並抽查引用的來源。
- **執行環境：** 只讀檔案。公開原始碼用 `curl` 從 `raw.githubusercontent.com` 取指定 commit 的檔案。qa 沒有送請求到 YouTube，沒有下載 `base.js`，沒有登入，沒有播放。
- **結論：** PASS（驗收 1～3）。

## 結果

| 項目 | 結果 | 證據 |
|---|---|---|
| 驗收 1：6 個問題各有結論 | PASS | 第 1～6 節開頭各有 1 段粗體的結論。第 7 節的結論表：1 可行、2 要實測、3 可行、4 有條件可行、5 由 lead 決定、6 有條件可行 |
| 驗收 1：來源 | PASS | 0.1 節列出 8 個來源與 commit 或雜湊值。`BJS2:<行號>` 的引用 94 處，其他來源寫檔案與行號 |
| 問題 4：必須送與點選 | PASS | 4.2 節有「必須送與不送」表。點選的 `/pagead/aclk` 不送，有 3 點理由：播放器不能開廣告主的網頁、只送回報等於回報沒有發生的事、介面不提供點選 |
| 問題 5：略過按鈕 | PASS | 建議照服務的規則：回應有略過設定，而且到 `skipOffsetMilliseconds` 才顯示，使用者按下才略過，送 `skip` 回報。lead 決定 84 第 1 點選 A，和建議相同 |
| 問題 6：結論與條件 | PASS | 有條件可行，條件 C1～C5 各有來源與實測項目。列出 3 種不可行的情況，不可行時 L5 改 B |
| 驗收 2：實測項目表 | PASS | 第 9 節 T1～T6 都有前提、步驟、判定方式。只列不做。記錄規則：寫檔前過濾，不記 cookie、token、`visitorData`、email |
| 驗收 3：sttc lint | PASS | `0 finding(s)` |
| 硬界線 | PASS | 0.2 節把參考實作的 6 種做法（回報固定的狀態 11、略過其他影片的分段、只等待不播放、`adPlaybackContext.pyv`、`enableAdPlacementsPreroll: false`）標成 **[記錄，不採用]**。文件沒有建議偽造身分、注入程式或縮短廣告 |
| 登入資料 | PASS | `rg -c 'SAPISID\|__Secure-\|cookie=\|Bearer [A-Za-z0-9]\|eyJ'` 0 筆 |
| 不確定的標記 | PASS | 每節最後有「不確定的部分」，各項標 **[不確定]** 並對應 T 編號 |

## 來源抽查

qa 抽查 17 處。內容都和文件的說明相符。

| 引用 | 檔案的內容 |
|---|---|
| GV `gvp/video_playback_abr_request.proto:23`、`:26` | 第 23 行 `server_stitched_dai_info = 21`，第 26 行 `repeated SsapPlaybackInfo ssap_playback_infos = 24` |
| GV `gvp/cuepoint.proto:12` | `PREFETCH = 6`，註解寫會送 `player/ad_break` 取 `ads_config` |
| GV `gvp/media_header.proto:9` | `optional string video_id = 2` |
| GV `src/core/SabrStream.ts:740-746` | 每個 cue point 寫 `adCpns: []`、`state: AdState.RATECONTROL_CLIENT` |
| GV `src/core/SabrStream.ts:661-664` | `video_id` 不同時印警告並略過這個分段 |
| GV `examples/onesie-request/main.ts:134` | `enableAdPlacementsPreroll: false` |
| YDS `sabr/processor.py:830-833` | 註解「Not sure what the magic value is for yet, but 11 appears to be accepted (and required)」 |
| YDS `sabr/processor.py:333-337` | `video_id` 不同時丟出 `SabrStreamError` |
| YDS `_video.py:2804-2807` | `adPlaybackContext` 設 `'pyv': True` |
| QA 第 64、93、108、116、118 行（`87335f6`） | 依序是：`daiType` 都是空的、`START` 卻沒有片頭廣告、`/ptracking` 2 次、廣告期間沒有 `player` 請求、推定同一個 SABR 連線。和文件的引用相同 |
| YSABR `src/youtube_sabr.rs:650-660`、`821-822`（`20ef18d`） | `AdCuepoint` 結構，與 `start_ms` 用 `floor`、`duration_ms` 用 `round` 的算法（3.3 節的比較） |

## 沒有驗證的項目

- `BJS2:<行號>` 的 94 處引用：要下載 `www.youtube.com` 的 `base.js`，qa 沒有下載。以 review 與文件 0.1 節的 SHA-256 為準。
- T1～T6 的實測：lead 安排使用者與 qa。T1、T2 要等 Y-SABR（PR #191）合併。T6 依決定 84 第 5 點的步驟。

## 原始資料

- scratchpad 的 `yads/check.sh`、`yads/check.out`、`yads/src/`（抽查用的公開原始碼）。
