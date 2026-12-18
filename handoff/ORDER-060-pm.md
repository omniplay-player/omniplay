# pm：0.6.0 的派工順序（2026-12-17）

## 背景

- 0.5.0 的目標任務只剩 UX-SKIP（修正中）。
- lead 用空出的名額先做 0.6.0：UX-STYLE-HOME 已派給 design-5（issue #331）。
- 0.6.0 的任務在 0.5.0 切線後才合併。

## 順序

| 順序 | 任務 | 派給 | 條件 |
|---|---|---|---|
| 1 | UX-STYLE-PROFILE | design-N | 下一個空出的名額。只改設定檔畫面，不和 UX-STYLE-HOME 衝突 |
| 2 | TD-FLAKY-START-FLAG | swe | 只改測試，任何時候可以派 |
| 3 | UX-SMOOTH-SCROLL | design-N | UX-STYLE-HOME 合併後 |
| 4 | UX-FLICK-SCROLL | design-N | UX-SMOOTH-SCROLL 合併後 |
| — | UX-LOADING | design-N | NF-OBS-NEXT 第 11 項的觀察完成後，排在下一個空出的名額 |
| — | UX-STYLE-DETAIL | design-N | DEF-EP-UNRELEASED 合併後 |

## 說明

- UX-SMOOTH-SCROLL 原本排在 UX-STYLE-HOME 之前。UX-STYLE-HOME 已先派，所以改到它合併後再派。2 個任務都改選片畫面的位置計算，同時做容易衝突。
- 條件式的 swe 任務（DSN-AUDIO-PREF、DEF-EP-UNRELEASED、UX-MYLIST-NF、UX-SKIP-NF）前提滿足時，排在本表之前。這 4 個都在等 Netflix 或 Disney+ 的觀察。
- 0.5.0 的修正任務（Redo、缺陷）一律排在本表之前。

## 更新 1（2026-12-18，空出的 swe 名額）

- 0.6.0 剩下的任務都在等條件：UX-LOADING 等第 11 項觀察，UX-STYLE-DETAIL 等 DEF-EP-UNRELEASED。條件式任務也都在等觀察。
- 空出的 swe 名額照下表派：

| 順序 | 任務 | 理由 |
|---|---|---|
| 1 | R-UXTRAILER | 研究文件，不和其他任務衝突。前提已滿足 |
| 2 | TD-NF-HOME-PINOT | 前提是「名額空著、其他任務都在等相依」。派工時仍成立才派 |

- 條件式任務的前提滿足時，排在本表之前。

## 更新 2（2026-12-18，空出的 swe 名額）

- R-UXTRAILER 已 Done。TD-NF-HOME-PINOT 的 PR #351 review PASS，改列進 0.6.0 的目標任務。
- 現在沒有可以派的任務。名額空著。
  - 0.6.0：UX-LOADING 等第 11 項觀察。UX-STYLE-DETAIL 等 DEF-EP-UNRELEASED。
  - 條件式任務：都在等 NF-OBS-NEXT 的觀察、DSN-OBS-AUD，或使用者回報。
  - TD-AV-TRACE、TD-DSN-PROGRESS-HB 的前提沒有滿足（lead 決定 108、DEF-DSN-PROGRESS-400）。
- 觀察結果回來、前提滿足時，pm 再通知 lead 派工。

## 更新 3（2026-12-18，缺陷 DEF-BACK-SHRINK）

- 使用者回報：播放中按 `Esc` 或 `Q` 返回後，視窗縮小（`handoff/USER-BACK-SHRINK.md`）。
- pm 登錄 DEF-BACK-SHRINK，列進 0.6.0 的目標任務。
- triage 寫好 `docs/triage/DEF-BACK-SHRINK.md` 後，派給空出的 swe 名額第 1 個。
- `release/v0.5.0` 也有這個缺陷時，修正先進 main，再 pick 到 release 線（決定 48）。這件事不擋 v0.5.0 promote。

## 更新 4（2026-12-18，TD-SUB-TWTERMS-LOG）

- 使用者要求列出台灣用語轉換換掉的詞對（lead 決定 118，`handoff/USER-SUB-TWTERMS-PAIRS.md`）。
- pm 登錄 TD-SUB-TWTERMS-LOG，列進 0.6.0 的目標任務。派給 swe。
- sa 的 REQ 寫好後，派給空出的 swe 名額。
- DEF-BACK-SHRINK 的 triage 先寫好時，DEF-BACK-SHRINK 先派。

## 更新 5（2026-12-18，R-DSN-PROGRESS）

- 使用者補充：Disney+ 能跨平台同步進度，讀回進度可行。
- pm 登錄研究任務 R-DSN-PROGRESS：只讀開源程式，找讀回進度的端點與欄位。不用帳號，不排版號。
- 順序：下一個空出的 swe 名額。DEF-BACK-SHRINK 的 triage 先寫好時，DEF-BACK-SHRINK 先。
- lead 讓 triage 做時，不占 swe 名額，可以馬上開始。

## 更新 6（2026-12-18，DEF-BACK-SHRINK 的根因）

- triage 根因：最大化的視窗中拖動影片，視窗取消最大化（UX-WINDRAG）。lead 決定最大化時不拖動。
- sa 改 REQ-PLAY-044 後，DEF-BACK-SHRINK 派下一個空出的 swe 名額。
- `release/v0.5.0` 也有這個缺陷。在 v0.5.0 帳號實測完成前合併時，pick 到 release 線，出 rc.3。qa 只重跑 UX-WINDRAG，其他報告加版本行。
- 來不及時，不擋 promote。v0.5.0 的 changelog 寫成已知問題，0.6.0 修正。

## 更新 7（2026-12-18，一頁到底）

- 使用者要求選片畫面「一頁到底」（`handoff/USER-CONTINUOUS-ROWS.md`）。
- pm 登錄 2 個任務：
  - UX-ROW-PREFETCH：排預先載入下一批（lead 的 (b)）。列進 0.6.0 的目標任務，派 swe。sa 寫好 REQ 後，派下一個空出的名額。
  - UX-CONTINUOUS-ROWS：(a) 連續捲動或 (c) 格狀。條件式，等使用者確認指哪一種。

## 更新 8（2026-12-18，空出的 swe 名額）

- DEF-BACK-SHRINK 的 PR #361 review PASS。空出的名額現在沒有可以派的任務，先空著。
  - 0.6.0：UX-LOADING 等第 11 項（使用者決定權限）。UX-STYLE-DETAIL 等 DEF-EP-UNRELEASED。
  - DSN-PROGRESS-READ 等第 28 項 O1～O4。UX-TRAILER-BTN 等第 31 項。NF-AUDIO-PREF 等第 29 項。
  - UX-CONTINUOUS-ROWS 等使用者確認。
  - 其他條件式任務的前提也沒有滿足。
- 下一次 Netflix 與 Disney+ 租約做完後，多數任務的前提會滿足，pm 再排序。

## 更新 9（2026-12-18，DEF-NF-PINOT-GATE）

- DEF-NF-PINOT-NOCACHE 的實測 FAIL。lead 判斷問題在 omniplay 讀 HTML 的方式，或拿到的 HTML 不同。
- pm 登錄 DEF-NF-PINOT-GATE，列進 0.6.0 的目標任務。第 1 步只做診斷，派空出的 swe 名額。
- 修正等下一次 Netflix 租約：qa 跑診斷，並做 NF-OBS-NEXT 第 33 項。
- DEF-NF-PINOT-NOCACHE 不再派。

## 更新 10（2026-12-18，TD-LOADER-STALE）

- UX-ROW-PREFETCH 的 review 提出 Loader 會送出過期的請求。pm 登錄 TD-LOADER-STALE（條件式，不擋 0.6.0 切線）。
- 順序：UX-ROW-PREFETCH 合併後，下一個空出的 swe 名額。2 個任務改同一個檔，不同時做。

## 更新 11（2026-12-18，0.6.0 的範圍與切線）

- UX-LOADING 與 UX-STYLE-DETAIL 改成條件式，不擋 0.6.0 切線。
  - UX-LOADING 等第 11 項，要使用者決定權限。
  - UX-STYLE-DETAIL 等 DEF-EP-UNRELEASED，它又等第 12e 項。
  - 2 個的時間都不確定。0.7.0 的 UX-CONTEXT-MENU-BROWSE 已 review PASS，要等 0.6.0 切線才能合併。
- 0.6.0 的目標任務現在都已合併。TD-NF-HOME-PINOT 是 Redo，照規則不擋。
- 切線時機：等 v0.5.0 promote 後再切。qa 不同時驗收 2 條版號線的 rc。
- 0.6.0 現在沒有可以派的任務。空出的名額：
  1. UX-CONTEXT-MENU-PLAYER：要用 BROWSE 的選單元件。lead 判斷可以從 BROWSE 的分支開始做時就派，否則等 BROWSE 合併。
  2. 條件式任務的前提滿足時，排在 1 之前。

## 更新 12（2026-12-18，空出的名額）

- UX-CONTEXT-MENU-PLAYER 的 PR #374 review PASS。空出的名額現在沒有可以派的任務，先空著。
- 剩下的 Pending 任務都有沒滿足的前提：
  - 要 Netflix 租約的觀察：UX-TRAILER-BTN（第 31 項）、NF-AUDIO-PREF（第 29 項）、DEF-EP-UNRELEASED（第 12e 項）、UX-MYLIST-NF（第 16 項）、UX-SKIP-NF（第 15 項）、DEF-NF-PINOT-ORDER（第 35 項）。
  - 要 Disney+ 租約的觀察：DSN-PROGRESS-READ（第 28 項 O1～O4）、DSN-AUDIO-PREF（第 30 項）。
  - 要使用者：UX-LOADING（第 11 項的權限）、UX-CONTINUOUS-ROWS（指哪一種）。
  - UX-STYLE-DETAIL 等 DEF-EP-UNRELEASED。其他條件式任務等觀察或使用者回報。
- 下一次 Netflix 與 Disney+ 租約做完後，多數任務的前提會滿足。pm 再排序。

