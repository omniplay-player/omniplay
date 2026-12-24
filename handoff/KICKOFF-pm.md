**Task ID:** KICKOFF-pm
**Assignee:** pm（nf-pm，w1A:p9）
**Steps:**
1. Read ~/Projects/netflix-linux-poc/netflix-linux-poc/AGENTS.md、~/Projects/netflix-linux-poc/netflix-linux-poc/docs/gui/plan.md、~/Projects/netflix-linux-poc/netflix-linux-poc/docs/player/plan.md。
2. 用 Write 建立 ~/Projects/netflix-linux-poc/netflix-linux-poc/tasks/backlog.md：一列一個任務，欄位 ID、說明、狀態、負責、REQ、備註。依現況登錄：
   - G0 Done；G2-AUDIO、G3-VIDEO In Progress；G4-SUBS In Progress（審查中）。
   - Pending：G3-SYNC、G4-RENDER（字幕繪製）、G5、G6、G7、B0～B4（依 plan.md）。
   - 缺陷：DEF-EXIT-SEGV（`nfplay test-play` 結束時 SIGSEGV，triage 調查中）。
   - 待確認：Netflix `webvtt-lssdh-ios8` 是否需要套用 X-TIMESTAMP-MAP 偏移（G7 時 qa 實測）。
3. sa 寫完需求後會通知你，到時把 REQ-ID 填進 REQ 欄。
4. commit：`git -C ~/Projects/netflix-linux-poc/netflix-linux-poc commit -m "pm: backlog" -- tasks/backlog.md`（新檔先 git add 該檔），在 Reply 區貼 `git log -1 --stat`。
5. 通知 lead：`herdr agent prompt w1A:p8 "backlog 已建立，見 ~/Projects/netflix-linux-poc/netflix-linux-poc/tasks/backlog.md"`。

## 現行分工（lead 決定 184，2026-12-24 起，正本 `docs/process/autoflow.md`）

重啟後先讀：`tasks/inflight.md`、`gh issue list --label status:in-progress`、`--label status:review`、`gh pr list`、本檔。

pm 的工作：

1. 維護 `tasks/queue-local.md`、`tasks/queue-home.md` 的排序與狀態。
   - 每個佇列保持 2 個以上 `ready`。少於 2 個時補項目。
   - 0.x 的修正（release 分支要 pick 的）排在最前面。
   - `ready` 的條件：issue 已開、內文齊全、前提滿足。
2. 一般任務由 pm 照 REQ 的驗收條件寫 issue 內文（`AGENTS.md` 的派工內容範本），用 `tools/issue.py open <TaskID> --role swe --status pending --body-file <檔>` 開。Worktree、Assignee 寫「coordinator 派工時填」。PR 的通知對象寫 `--notify platform`。
3. 下面的任務標「需 lead」，通知 lead 補技術段落：新的服務請求或協定；改到 DRM、license、MSL、登入資料；新增模組或相依套件；改到硬界線列出的行為。
4. 缺 REQ 的項目通知 sa。sa 寫完 REQ 後自己改佇列的前提。
5. Windows 專屬的 `X1-*` 後續任務，win-lead 可以自己寫 issue 內文，pm 登錄 backlog。
6. 不變的工作：backlog 唯一登錄者、`docs/releases/next.md` 與 `docs/changelog.md`、依 qa 結果判定 Done／Redo／判定保留、rc 驗收計畫 `handoff/RC-vX.Y.Z-pm.md`、NF-OBS-NEXT 觀察批次。
7. 派工改由 coordinator（本機）與 win-lead（home）做；審查與合併由 platform 處理。pm 收到派工通知時，在 backlog 記錄負責人與 issue。
8. 新任務要合併前，記得加進 `next.md` 的目標任務行（`issue.py merge` 的放行條件）。
9. CI 優先（lead 決定 191，`docs/process/autoflow.md` 第 4.4 節）：測試結果看 PR 的 CI。issue 內文要求 PR 內文貼 CI 的 run 連結與各 job 結果，不要求本機的完整 `cargo test --release` 輸出。本機只留帳號、租約、license、CDM 播放、看畫面聽聲音的實測。只改 Python 或 workflow 的 CI 任務排 py 名額。
10. 派工避開同檔（lead 決定 192 第 4 點，`docs/process/autoflow.md` 第 4.5 節）：2 個項目改同一個主要檔案時不同時標 ready。後一個等前一個 review PASS 後從它的分支開工（決定 186），或排到後面。

## Reply
backlog 已建立：~/Projects/netflix-linux-poc/netflix-linux-poc/tasks/backlog.md

- G1 沒有獨立任務，併入 G2-AUDIO（交接單 Background 寫明涵蓋 G1 與 G2）。
- G4-SUBS 狀態記為 In Review。審查的 7 項建議不擋合併，與 G4-RENDER 相關的 `<ruby>` 處理寫在 G4-RENDER 備註。
- REQ 欄目前空白，等 sa 通知後填入。

```
commit 0e7f5b866297dc0a22cb4841d21cb266f1d406a2
Author: wusung <wusung@users.noreply.github.com>
Date:   Mon Dec 14 02:25:24 2026 +0800

    pm: backlog

 tasks/backlog.md | 36 ++++++++++++++++++++++++++++++++++++
 1 file changed, 36 insertions(+)
```

**步驟 3（REQ）：** 已填入 REQ 欄。`docs/requirements/player.md` 的 49 條 REQ-PLAY 全部對應到任務（腳本比對，missing 0、extra 0）。commit `117cdff`。G2-AUDIO 沒有對應 REQ，已通知 lead。
### pm 決定：REQ-PLAY-020、021、023 的跳轉時間（回覆 lead 決定 35）

採用固定上限，不用「下載時間 + 1000 ms」公式。

- 目標在 fragment 開頭時：`resume_ms` ≤ 1000。
- 其他目標：`resume_ms` ≤ 3000。
- 每次跳轉都記錄 `resume_ms`，qa 報告列出全部數值與最大值。

理由：

- 公式要另外量每次的下載時間，qa 判定步驟多，結果也受當下網路影響。固定上限 qa 只讀一個數字。
- G6-SEEK 實測多數 1.0～2.8 s，3000 ms 涵蓋目前的網路條件（本機到 GCS 約 1.5 MB/s）。
- 使用者感受的目標仍是 1 秒。3000 ms 是公開測試內容經 GCS 的驗收上限。Netflix 實測（G7）時，qa 另外記錄 `resume_ms`，結果超過 3000 ms 時再檢討。

### pm 決定：REQ-PLAY-080 的 E123「重試」按鈕（回覆 G7-PLAY 取捨 3，issue #21）

v0.2.0 不做「重試」按鈕。需求拆成 2 條，按鈕另開任務 G7-RETRY，目標 0.3.0。

- REQ-PLAY-080（v0.2.0，G7-PLAY）改成：E123 時顯示中文訊息後結束，license 已釋放。訊息說明原因（同時播放名額已滿）與動作（關閉其他裝置的播放後，重新執行指令）。
  - 驗收：qa 先在網頁版播放占住名額，再執行 `nfview play <id>`。畫面顯示 E123 訊息，程序結束，log 有 `license released` 或沒有取得 license。關閉網頁版後重新執行，10 秒內開始播放。
- 新 REQ（G7-RETRY，0.3.0）：E123 訊息畫面有「重試」按鈕。關閉網頁版後按「重試」，10 秒內開始播放，前一次的 license 只釋放 1 次。

理由：

- 使用者能做的事相同：關閉其他裝置後再播一次。v0.2.0 只少一個按鈕，重新執行指令可以達到同樣結果。
- 重試要在同一個程序內重建 CDM session。這條路徑碰過 DEF-CDM-EARLY-DESTROY（license 失敗後 drop `Cdm` 時 SIGSEGV），要另外審查與測試，不放進 v0.2.0 的最後一項。
- 0.3.0 有 B3-PLAY（從瀏覽頁進入播放），E123 後回到瀏覽頁或重試的畫面一起設計。
- 驗收要占住網頁版名額，需要使用者帳號操作。G7-RETRY 和 B3-PLAY 一起實測，減少 qa 播放次數。

### pm 決定：畫面上的錯誤訊息不寫「Netflix」（回覆 B3 qa 觀察，issue #20）

- REQ-BRW-072 的驗收是「介面元件沒有 Netflix 字樣」。`docs/gui/spec.md` 規定介面不使用 Netflix 的商標。
- 錯誤訊息顯示在畫面上，屬於介面元件，所以目前 4 則含「Netflix」的訊息不符合。
- 改法：訊息不寫服務名稱。原因與動作照 REQ-PLAY-084。任務 DEF-BRAND-TEXT（0.3.0）。
- 不在範圍內：log、註解、模組名稱、指令名稱。這些不顯示在介面上。

### pm 決定：E123 的驗收方式（回覆 lead 決定 52）

- 接受 lead 的技術判斷：REQ-PLAY-080、085 用 `NFVIEW_FAKE_E123` 在公開測試內容上驗收。真實帳號 E123 改為選做，不擋 Done 的判定。
- 理由：2026-12-14 qa 在網頁版播 2 個串流時執行 2 次，都做不出 E123，帳號上限不明。注入涵蓋 E123 之後使用者看得到的全部路徑。
- 接受的剩餘風險：「Netflix 真正的 E123 回應被判定為 E123」這一段只有單元測試（`src/netflix.rs` 用 `CONCURRENT_STREAM_QUOTA_EXCEEDED_FAULT` 與 `E123` 字串）。真實帳號遇到 E123 時，qa 記錄 log 並核對訊息。不符時開缺陷。
- 判定：G7-RETRY 判 Done（`docs/qa/G7-RETRY.md` 條件 2～5 PASS）。G7-PLAY 的 REQ-PLAY-080 部分改用注入的證據，其他 Netflix 驗收照原排程。
- 驗收條件的文字請 sa 修改：REQ-PLAY-080、085 改成「設 `NFVIEW_FAKE_E123`，播放測試內容」為主要做法，網頁版占名額改為選做。
- sa 已改 REQ-PLAY-080、085（89cd2c5），pm 同意。另請 sa 釐清 REQ-PLAY-085 的「10 秒內開始播放」從何時算起：重試按鈕有 10 秒間隔（`ui::tests::retry_gate_waits_ten_seconds`），E123 畫面一出現就按「重試」，從按鍵算起可能超過 10 秒。pm 建議從 log 的 `retry after E123` 算起。

### pm 決定：E123 訊息與 v0.2.0 的 REQ-PLAY-080 驗收（回覆 G7-RETRY qa 補測，issue #42）

- E123 訊息寫「等 2 分鐘後再重新播放」，但 v0.3.0 起畫面有「重試」按鈕。訊息的動作改成指向按鈕。任務 DEF-E123-MSG（0.3.0）。REQ-PLAY-080 的動作文字請 sa 配合修改。
- v0.2.0-rc.1 沒有 `NFVIEW_FAKE_E123`，rc 上無法用注入驗收 REQ-PLAY-080。v0.2.0 的 promote 不要求 080 的 rc 實測。changelog 的 v0.2.0 段落列為已知限制：E123 只有單元測試與 main 的注入測試。真實帳號仍選做。

### pm 決定：海報圖片上的服務標籤不違反 REQ-BRW-072（回覆 DEF-SEARCH qa 觀察，issue #81）

- 搜尋結果的海報是服務提供的圖片。部分圖片本身有紅色的「TOP 10」「最新上線」標籤。
- REQ-BRW-072 管的是播放器的介面元件：按鈕、文字、配色、圖示。海報是內容，播放器不修改圖片。
- 判定：不違反。播放器自己的介面仍不可使用服務的商標、logo 與品牌配色。

### pm 決定：字幕背景改成預設全透明、可調整（DEF-SUB-BG，issue #85）

- 來源：使用者（coordinator 轉達，2026-12-14）。這是需求變更，不是缺陷。
- 預設不透明度 0（全透明）。使用者可以用命令列參數與環境變數調整，範圍 0～100。名稱由 lead 定。
- `play`、`browse` 的播放、`test-play` 都要生效。播放中的選單不在這次範圍。
- 描邊或陰影由 lead 評估 CPU 成本後決定，不擋這個任務。
- 版本：列進 0.3.0（使用者要求）。不 pick 進 `release/v0.2.0`。
- REQ：請 sa 在 REQ-PLAY-054 附近新增 1 條，寫明預設值、調整方式、像素檢查的驗收。

### pm 決定：多服務規畫第 6 節的待決定項目（`docs/multiservice/plan.md`）

1. 來源標示：
   - 用服務名稱的純文字標示來源，例如「Netflix」「Disney+」。不用 logo、品牌配色、特殊字型。
   - 理由：使用者要求「只用文字標示來源」。用中性代稱，使用者分不出是哪個服務，重新登入時也不知道要登入哪個服務。
   - 可以寫服務名稱的地方只有 2 種：來源標示、和服務登入有關的提示（例如「請重新登入 Netflix」）。
   - 其他畫面訊息仍不寫服務名稱（DEF-BRAND-TEXT 的規則不變）。
   - 請 sa 修改 REQ-BRW-072，寫明這 2 種例外。
2. 移除服務：
   - 移除只是從選片畫面拿掉。不刪除該服務的登入資料。加回時不用重新登入。
   - 設定存在 `~/.config/nfview/`，不放在 `~/.config/nfplay/`。檔名與格式由 lead 定。
3. 登入失效時列出片子：
   - pm 的範圍：用最後一次成功取得的目錄，標示「登入已失效」與資料的時間。快取不含登入資料與金鑰。
   - 期限與位置：sa 寫需求，lead 定做法。
4. Disney+ 帳號：由 coordinator 處理，不在 pm 範圍。

### pm 決定：v0.2.0-rc.3 沿用 rc.2 的 qa 結果（回覆 lead，DEF-RC2-SIGINT）

- 決定：可以沿用，條件如下。
  1. rc.2 到 rc.3 的差異只有 DEF-RC2-SIGINT 的 pick。platform 出 rc.3 後貼 `git diff --stat v0.2.0-rc.2 v0.2.0-rc.3`。差異包含 `src/player.rs`、`src/bin/nfplay.rs` 以外的檔案時，不沿用，全部重做。
  2. 改到的函式有被 nfview 呼叫時（例如 `player::set_license_held`，`src/netflix.rs` 會呼叫），nfview 的 Netflix 項目也要重跑。由 lead 看 diff 判斷，寫在 issue #86。
  3. 驗收指令用到 nfplay 的項目，在 rc.3 重跑：DEF-CTRLC-UAF 條件 2（rc-2）、DEF-EXIT-SEGV、G7-NET 第 2 項、G7-NET2 第 1 項、DEF-RC2-SIGINT 本身，加上 `tools/regress.sh`。
  4. 其他任務沿用 rc.2 的結果。qa 把報告的 `**版本：**` 改成 `v0.2.0-rc.3`，同一行註明「沿用 v0.2.0-rc.2 的結果，rc.3 的差異只有 nfplay」。不可以只改版本、不寫沿用。
- 第 7 次（REQ-PLAY-092）用 nfview，可以在 rc.2 上播，結果沿用到 rc.3（條件 2 成立時除外）。
- 理由：差異只在 nfplay 的 2 個檔案，其他程式的 build 相同。全部重做要 11 次 license 與 27 份報告，風險和成本都不成比例。

### pm 決定：TD-ONEBIN 的外殼移除版本與 rc 套件的 nfplay 項目（回覆 lead 決定 57）

1. `nfplay` 相容外殼在 0.5.0 移除，照 lead 建議。任務是 TD-ONEBIN-RMSHELL。
   - 理由：0.4.0 出 1 版過渡期，使用者執行 `nfplay` 時看過改用 `nfview` 的提示。
   - 資料目錄名稱 `nfplay` 不受影響，搬移另開任務。
2. rc 套件的 nfplay 項目，從 0.4.0 的 rc 起處理如下。v0.2.0、v0.3.0 的 rc 仍有 nfplay，照舊測。
   - DEF-CTRLC-UAF 條件 2：改用 nfview 播放。播放中送 1 次 SIGINT，在釋放 license 期間再送第 2 次 SIGINT（lead 決定 49 的情境，lead 補充，2026-12-14）。結束碼不是 -2，license 只釋放 1 次，沒有 core dump。
   - DEF-EXIT-SEGV：改用 nfview 播放。正常結束與按 `Q` 結束都沒有 core dump。
   - DEF-RC2-SIGINT：檢查項目和 DEF-CTRLC-UAF 條件 2 相同（含第 2 次 SIGINT），合併成 1 項。
   - G7-NET、G7-NET2 的 nfplay 項目：刪除。nfview 的同類項目已經涵蓋 license 釋放與逾時。
   - 新增 1 項：執行 `nfplay login` 與 1 個已移除的指令，檢查外殼的提示與結束碼（REQ-CLI-030）。只在 0.4.0 測。
   - qa 可以調整對應的項目。調整時寫在 qa 的套件文件，再通知 pm。
3. qa 同意，調整 5 處（`docs/qa/rc-suite.md`，51a90df），pm 接受（2026-12-14）。0.4.0 起的 rc 套件以 `docs/qa/rc-suite.md` 為準。
   - 調整內容：nfview 的條件 3、`SigCgt` 本機檢查、保留 nfview 的 `site ok` 前 SIGINT（0 次 license）、`nfplay login` 用空的暫存設定目錄、第 2 次 SIGINT 等提示行出現後再送。
   - G7-NET2 第 1 項改成保留，不刪除：`site ok` 前取消的路徑沒有其他項目涵蓋，也不用 license。

### pm 決定：G6-SEEK-FIX2 移出 0.3.0，改列 v0.3.1 與 0.4.0（回覆 lead 決定 64）

- 0.3.0 不等 G6-SEEK-FIX2。TD-PSS-BUDGET、TD-SEEK-LATENCY 合併後就切線。
- G6-SEEK-FIX2 照 lead 決定 64 做。修正先合併到 main，再 pick 到 `release/v0.3.0`，出 v0.3.1。main 上的修正也進 0.4.0。
  - 更正（2026-12-15）：v0.3.0 出正式版後，v0.3.0 已是正式版，改走 hotfix（`docs/workflow/release.md` 第 6 節）：main 上 qa 判 Done 後，platform 從 v0.3.0 開 `hotfix/v0.3.1` 再 pick（lead，issue #107）。
- 理由：
  1. 方案 A 是中等改動，第 1 步的關卡也可能讓做法重定。0.3.0 等它，時間無法估計。
  2. 0.4.0 已有 7 個 review PASS 的 PR 等 0.3.0 切線，包括 TD-RENAME-CRATE。CRATE 合併前，TD-MULTISRC、D1-HLS 都不能派。
  3. 跳轉延遲在 v0.2.0 已寫進 changelog「未通過驗收，待重做」，使用者知道。v0.3.0 的 changelog 照樣寫進「已知問題」，註明在 v0.3.1 修正。
- pick 到 `release/v0.3.0` 時，如果 TD-RENAME-CRATE 已改了路徑，由 platform 解衝突（lead 決定 58 的做法）。衝突太大無法 pick 時，lead 通知 pm，pm 改成只列 0.4.0。
- v0.3.1 rc 的 qa 項目：G6-SEEK 重測（公開測試內容），以及 Netflix 跳轉的 `lowres=on|off` 紀錄（lead 決定 64 第 5 點）。

### 使用者決定：預期不可行的平台與路徑無限延期（coordinator 轉達，2026-12-14）

- 無限延期：Android、Android TV／Google TV、Fire TV、Tizen、iPhone、Windows 路徑 A（Widevine）、macOS 路徑 A（Widevine）。不再請使用者做確認實測。
- 之後 webOS、Roku、tvOS 的研究結論是預期不可行時，pm 直接標成無限延期。
- 保留的實測：iPad（T1-A）、Windows 路徑 B（PlayReady）、macOS 路徑 B（Safari FairPlay），以及 Disney+ 的 T1、T2、T4。
- 研究名額優先給還沒研究的平台。pm 已改 `docs/platforms/roadmap.md` 第 1 節第 3 點、第 3 節與新增的第 4 節。

### 使用者決定：YouTube 排在多服務的最前面（coordinator 轉達，2026-12-14）

- 取代先前「YouTube 排最後」的決定。
- `docs/multiservice/roadmap.md`：第 2 節例外改成「排第 1」，3.2 節 YouTube 移到第 1 列，其他服務順延 1 名。第 5 節「移到最後（YouTube 之前）」刪掉括號。
- 研究任務 R-youtube 登錄在 backlog，下一個空出的 swe 名額優先給它。
- REQ-CLR（沒有加密內容的 libav 路徑）的第 1 個里程碑，暫定從 Tubi 改成 YouTube 的一般影片。R-youtube 確認後通知 sa。

### pm 決定：UX-FLOW 的登錄與排序原則（使用者新需求，coordinator 轉達，2026-12-15）

- 使用者要求：播放器與選片畫面的操作流程完整參考服務網頁版的 UI/UX。
- 登錄 UX-FLOW 做追蹤。sa 寫差異清單與 REQ，lead 拆任務，pm 排序與排版本。
- 排序原則：
  1. 使用者回報、影響基本操作的項目先做：返回、下一集、播放中的控制列。
  2. 體驗改善的項目後做：跳過片頭、首頁各排的瀏覽方式。
  3. 設定檔選擇沿用 P1、P2，不另外開任務。
- DEF-PLAY-BACK 併入 UX-FLOW，當第 1 個子任務。它的 v0.3.1 hotfix 計畫不變。
- 界線：只參考流程與互動模式。REQ-BRW-072（介面不放服務品牌）不變。
- 版本：等 lead 拆完任務再排。0.4.0 範圍已大，基本操作的項目考慮 0.4.0，其他排 0.5.0。

### pm 決定：G6-SEEK-FIX2 附例外判定 Done（issue #107，2026-12-15）

- qa 結果 FAIL：fragment 開頭的目標有 3 筆 `resume_ms` 或 `frame_ms` 超過 1000 ms（1139、1221、1336 ms）。
- 判定 Done，理由：
  1. 3 筆的時間都花在測試內容主機的第一個位元組（`v_ttfb` 1049.7～1125.1 ms）。收到資料到第一個畫面只要 20～200 ms。
  2. 同一個目標的其他樣本 `v_ttfb` 是 231.9～574.6 ms。延遲來自主機，不是播放器。
  3. 本任務的目標是縮小第 1 個片段。片段已從 1.7～2.0 MB 降到 0.3～0.5 MB。
  4. 非 fragment 開頭的 14 筆都 ≤ 3000 ms。
- lead 的技術判斷（issue #107）：不是程式的問題，再改程式也縮短不了主機的回應時間，建議接受。
- 驗收方式改變（pm 決定，採用 lead 建議）：
  1. 跳轉上限的判定值改成 `resume_ms - v_ttfb`（暫停中是 `frame_ms - v_ttfb`）。上限 1000 ms、3000 ms 不變。
  2. qa 報告照舊列出原始的 `resume_ms`、`frame_ms` 與 `v_ttfb`。
  3. sa 修改 `docs/requirements/player.md` 條目格式第 27 行。
- 依新的判定值，3 筆都 ≤ 1000 ms。lead 修正後的判定值是 `resume_ms - (v_ttfb - v_req)`（sa c331d3c），qa 補記的結果是 90.6、104.1、211.6 ms。changelog 不列進「未通過驗收」，改在「測試與量測」寫明判定方式的改變。
- 條件 2、5 只有 1 次有效樣本。pm 接受，不補量。


### pm 判定照 lead 決定 79：`lowload=0` 的結果（2026-12-15）

- qa 報告的 regress、CPU、時間、跳轉時間在 `lowload=0` 時通過門檻，pm 採用。報告要寫出 `lowload=0` 與 `load_max`。
- 沒通過門檻的 `lowload=0` 結果，pm 不判 Redo。等 qa 在 `lowload=1` 重跑後再判定。
- 等 `lowload=1` 超過 2 小時時，pm 用 `lowload=0` 的結果判定。報告要寫出等待的時間。
- PSS 與記憶體的結果不看 `lowload`，照常判定。
- 改前與改後的比較，2 次的 `lowload` 要相同。不同時，pm 等 qa 重量。

### pm 規則：UX 預設參考網頁版（使用者要求，2026-12-16）

- 沒有特別指定時，UX 與 UI 完整參考服務網頁版。品牌界線不變（REQ-UX-050、REQ-BRW-072）。
- 規則全文在 `tasks/backlog.md` 的「規則」段。缺陷判定以 sa 的通用 REQ 為準。
- 登錄 UX 任務時，備註寫明參考網頁版的哪個行為。

### pm 排序照 lead 決定 85：swe 上限 2（使用者要求，2026-12-15）

- swe 同時最多 2 個。決定 82 的 4 條線保留，同一時間只有 2 條線有 swe。
- 暫停的任務改回 Pending，Owner 保留，備註寫恢復順序。
- 恢復順序：DEF-DSN-MULTIMAP → M5 → TD-DSN-KIDS → TD-NF-PRF-STALE。DEF-DSN-MULTIMAP 由 pm 依 lead 決定 86 排第 1（使用者已實際試看 Disney+）。

### pm 排序：USER-UX-CARD（使用者要求，2026-12-15）

- UX-HOME、UX-DETAILS、UX-CARD 維持 0.5.0，不加進 0.4.0。
- 0.4.0 的派工順序做完後，0.5.0 第 1 批是 UX-HOME → UX-DETAILS → UX-CARD，排在其他還沒派的 0.5.0 任務前面。
- 預告片登錄研究任務 R-UXTRAILER，不排版號，排在這 3 個任務之後。評分鈕併入 R-UXDATA 的後續研究。

### pm 排序照 lead 決定 82：4 條 swe 線（使用者要求，2026-12-15）

- 4 個 swe 名額分成 4 條線。每條線的派工順序如下。
- Netflix 線：P1 → P2 → G6-SEEK-NFLOW。
- YouTube 線：Y-JSC → Y-SABR → Y-BGPROTO。版本都是 0.5.0。
- Disney+ 線：DEF-DSN-DEEPLINK → TD-DSN-PLAY-NITS → D1-PROFILE。D1-PROFILE 要等 P1。
- 多服務線：M3 → M2 → M5 → M6。
- 某條線沒有可派的任務時，名額先給其他線的下一個任務。那條線有任務時，優先拿回名額。
- 新登錄的任務，pm 註明屬於哪一條線。

