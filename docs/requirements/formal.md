# 形式化規格需求（TLA+，FORMAL-*）

本文件寫出用 TLA+ 寫規格、用 TLC 做模型檢查的需求，每條都可驗收。來源是使用者要求（peer 轉達），lead 決定 225，任務內容在 `wt/lead-build/formal-tla.md`（2026-12-26）。廣告的實作仍是第 1 優先，這件事不擋它。

## 前提

- 範圍有 3 份規格：工作流（FORMAL-WORKFLOW）、廣告（FORMAL-ADS）、播放器（FORMAL-PLAYER）。另有 2 個任務：依工作流規格修改 `tools/lowload.sh`（TD-LOWLOAD-LOAD-FIRST），CI 跑 TLC（TD-CI-TLC）。
- 順序：FORMAL-WORKFLOW、TD-LOWLOAD-LOAD-FIRST、FORMAL-ADS、FORMAL-PLAYER。TD-CI-TLC 可以和 FORMAL-WORKFLOW 一起做。
- FORMAL-ADS 排在 Y-ADS-REQ4（#874）與 #869 合併之後。廣告的協定還在改（決定 224），太早寫要重寫。
- 都是 py 任務（只有文件、腳本、CI），不佔 cargo 名額。反例轉成的 Rust 單一測試例外，見 REQ-FML-005。
- 驗收用 PR 的 CI（決定 191）。
- 第 4、5 節的性質清單由 sa 從現有的 REQ 整理（lead 確認，`wt/lead-build/reply-formal-req.md`）。第 2 節的性質照 lead 的清單。

## 用詞

| 詞 | 意思 |
|---|---|
| 規格 | `docs/formal/<名稱>.tla` |
| 模型設定 | `docs/formal/<名稱>.cfg`，列出常數、要檢查的 invariant 與 temporal property |
| 說明檔 | `docs/formal/<名稱>.md` |
| 反例 | TLC 找到違反時印出的狀態序列 |
| 對應表 | 說明檔裡的表：每個 action 對應程式的哪個函式或指令 |

## 1. 共通

| REQ-ID | 敘述 | 驗收條件 | 里程碑 |
|---|---|---|---|
| REQ-FML-001 | 工具只用 `tla2tools.jar`，固定 1 個版本。下載後比對 sha256，雜湊寫在 CI 檔。Java 用 CI 映像的版本或 `actions/setup-java`。不加其他工具。 | review 檢查：CI 檔有固定的版本與 sha256，下載後比對，不符時 job 失敗。沒有 `tla2tools.jar` 以外的形式化工具。 | TD-CI-TLC |
| REQ-FML-002 | CI 只在 linux job 跑 TLC。每份規格限時 5 分鐘，`-workers 2`。模型用小常數，例如 PR 3 個、agent 3 個、廣告 2 則。TLC 找到違反、超過時間或語法錯誤時，job 失敗。workflow 檔照舊：不用 secrets，不用 `pull_request_target`，`permissions: contents: read`。 | 開 1 個測試 PR，把 1 個 invariant 改成一定違反：linux job 失敗，log 有 TLC 的反例。改回後 job 通過。每份規格的 TLC 時間從 log 複製，都在 5 分鐘以內。review 檢查 workflow 檔的 3 項規則。 | TD-CI-TLC |
| REQ-FML-003 | 每份規格附 1 份說明檔，寫 4 項：(1) 對應哪些 REQ 或決定。(2) 抽象掉什麼：時間只用步驟，負載只用「高」與「低」，網路只用「成功」與「失敗」。(3) 對應表：每個 action 對應程式的哪個函式或指令。沒有這張表，反例不能轉成測試。(4) liveness 的公平性假設，例如 platform-merge 的動作是 WF，`merge:hold` 最後會拿掉。 | review 檢查：說明檔有 4 項。規格裡每個 action 都在對應表裡，對應的函式或指令在 repo 裡找得到。 | FORMAL-WORKFLOW、FORMAL-ADS、FORMAL-PLAYER |
| REQ-FML-004 | 性質寫成 TLA+ 的 invariant 或 temporal property，模型設定列出每 1 個要檢查的項目。每個性質在說明檔寫出對應的 REQ-FML 編號。TLC 的 deadlock 檢查打開，正常結束的狀態另外標出，不算死結。 | CI 的 TLC 通過，log 列出模型設定的每個項目。review 檢查：本文件每 1 條性質的 REQ，在模型設定與說明檔都有。 | FORMAL-WORKFLOW、FORMAL-ADS、FORMAL-PLAYER |
| REQ-FML-005 | 反例轉成回歸測試。工作流：用 bash 測試 `tools/lowload.sh`，照反例的順序啟動 2 個程序。廣告與播放器：照反例的事件順序，寫 Rust 單一測試，餵給現有的狀態機函式。測試的名稱或註解寫出對應的 REQ-FML 編號。 | CI 跑這些測試，都通過。review 檢查：每個在任務中找到過的反例，都有 1 個測試。 | FORMAL-WORKFLOW、TD-LOWLOAD-LOAD-FIRST、FORMAL-ADS、FORMAL-PLAYER |
| REQ-FML-006 | 不碰硬界線。規格與測試都不用真的帳號、cookie、金鑰、token。廣告的模型只用抽象的分段與狀態，不用真實的影片資料。 | review 檢查：`docs/formal/` 與新增的測試沒有 cookie、token、金鑰、帳號的值，也沒有讀取登入資料目錄的程式。 | FORMAL-WORKFLOW、FORMAL-ADS、FORMAL-PLAYER |

## 2. 工作流（FORMAL-WORKFLOW）

規格：`docs/formal/workflow.tla`、`workflow.cfg`、`workflow.md`。模型的範圍：

- nfperf.lock。
- 本機的 cargo 名額 2 個，`py` 另計 2 個。
- home 的建置鎖：同一時間最多 1 個建置（決定 217 第 1 點）。
- PR 佇列：review PASS、regress、合併。
- `merge:hold`（`docs/workflow/issues.md`）。
- 看門狗的喚醒（決定 205）與重開機後的恢復。

| REQ-ID | 敘述 | 驗收條件 | 里程碑 |
|---|---|---|---|
| REQ-FML-010 | 沒有死結。任何狀態都有下一個 action，或是說明檔標出的正常結束狀態。 | TLC 的 deadlock 檢查打開，通過。 | FORMAL-WORKFLOW |
| REQ-FML-011 | 持有鎖時不等外部條件（PR #908 review）。外部條件是負載，或別的角色的動作。持有鎖的時間只能是固定的短時間，和外部條件無關。例如拿到鎖後確認 1 次負載，不符合就放開鎖。`--wait` 這類「等外部條件的逾時」不算符合，因為逾時以前仍然一直拿著鎖。命令本身執行的時間不算在內，那是鎖的用途。模型寫成有上限的 invariant：持有鎖時，不符合的負載取樣最多 `HeldMax` 次，`HeldMax = 1`，而且 `HeldMax < WaitMax`。只檢查「不是永遠持有」不夠，TLC 找不到這個問題。 | TLC 的 invariant 檢查通過，模型設定是 `HeldMax = 1`。用「現在的協定」的模型設定時，TLC 回報這條違反（REQ-FML-017）。 | FORMAL-WORKFLOW |
| REQ-FML-012 | review PASS 的 PR 最後會合併（liveness）。公平性假設寫在說明檔：platform-merge 的動作是 WF，CI 最後會完成，`merge:hold` 最後會拿掉。 | TLC 的 temporal property 檢查通過。 | FORMAL-WORKFLOW |
| REQ-FML-013 | 同一個 PR 不合併 2 次。 | TLC 的 invariant 檢查通過。 | FORMAL-WORKFLOW |
| REQ-FML-014 | 同一時間最多 1 個 Netflix 租約（`handoff/NETFLIX-SESSION.md`）。 | TLC 的 invariant 檢查通過。 | FORMAL-WORKFLOW |
| REQ-FML-015 | 名額與建置鎖：本機同一時間的 cargo 任務不超過 2 個，`py` 任務不超過 2 個。home 同一時間最多 1 個 cargo build、test 或 clippy（決定 217）。 | TLC 的 invariant 檢查通過。 | FORMAL-WORKFLOW |
| REQ-FML-016 | 看門狗與重開機：重開機後，持有鎖的程序都不在了，鎖檔不擋住新的程序。看門狗只 prompt 閒置的 pane，同一件事在模型的 1 段期間只 prompt 1 次（`docs/workflow/hooks.md`）。重開機後，沒完成的 PR 最後仍會合併（和 REQ-FML-012 相同的公平性）。 | TLC 檢查通過。說明檔寫出重開機在模型裡怎麼表示。 | FORMAL-WORKFLOW |
| REQ-FML-017 | 先照現在的 `tools/lowload.sh` 寫協定（第 1 步 `flock -w` 拿鎖，第 2 步才等負載，等的期間一直拿著鎖），重現 2026-12-25 的反例：qa 拿著 nfperf.lock 等負載低於 4，platform-merge 的 regress 一直排隊。再寫修正後的協定，TLC 通過。2 種協定都留在規格裡，用模型設定切換。 | 用「現在的協定」的模型設定：TLC 回報 REQ-FML-011 違反，反例和上面的情況相同，反例記在說明檔。用「修正後的協定」的模型設定：REQ-FML-010～016 都通過。 | FORMAL-WORKFLOW |

## 3. 修改 lowload.sh（TD-LOWLOAD-LOAD-FIRST）

| REQ-ID | 敘述 | 驗收條件 | 里程碑 |
|---|---|---|---|
| REQ-FML-020 | `tools/lowload.sh` 照 REQ-FML-017 驗過的修正協定修改。先不拿鎖等負載。負載符合 `--max` 與 `--hold` 時，用 `flock -n` 試拿鎖。拿不到就回去等，不排隊。拿到之後再確認 1 次負載，不符合時放開鎖，回去等。`--wait` 照舊算總等待時間，逾時結束碼 124。輸出的 `lowload:` 行格式不變。`--no-lock` 照舊。 | bash 測試照 REQ-FML-017 的反例，啟動 2 個程序：第 1 個在高負載下等待，第 2 個是 regress。第 2 個的等待不超過 `--hold` 加 5 秒。負載用測試替身，不真的拉高 CPU。原本的 `lowload.sh` 測試都通過。 | TD-LOWLOAD-LOAD-FIRST |
| REQ-FML-021 | 取捨寫在 `docs/formal/workflow.md`：修正後，regress 可能一直先拿到鎖，等低負載的量測一直拿不到。這可以接受，regress 優先。 | review 檢查：說明檔有這段取捨。 | TD-LOWLOAD-LOAD-FIRST |

## 4. 廣告（FORMAL-ADS）

規格：`docs/formal/ads.tla`、`ads.cfg`、`ads.md`。範圍：片頭與片中廣告、略過、SABR 的廣告與正片分流、分段缺失、解碼失敗、`ad_break` 的回應。對應的 REQ 是 `docs/requirements/multi-service.md` 的 REQ-YT-022、028、080～084，以 FORMAL-ADS 開工時 main 上的版本為準。片中廣告第 2 版還沒有資料（決定 218），模型照第 1 版：有實際的片中廣告時停止。

| REQ-ID | 敘述 | 驗收條件 | 里程碑 |
|---|---|---|---|
| REQ-FML-030 | 廣告沒結束前，正片的分段不交給 engine 播放（REQ-YT-080）。正片開始前收到清單外的影片 id（不是正片，也不是任何 1 則廣告的 `externalVideoId`）時，停止，之後沒有正片的分段交給 engine（REQ-YT-080，決定 245 第 4 點）。例外：使用者按了這個時段的略過以後，正片開始或接著播之前收到的清單外分段丟掉，接著播正片（REQ-YT-081）。每個時段有自己的略過狀態：片頭的略過不算片中的時段，片中的略過也不算下一個片中的時段。沒有按這個時段的略過時，照本條停止（lead，`wt/lead-build/lead-998-fml030.md`、`wt/lead-build/r1000.md`「片中略過」）。片中時段的例外在 DEF-YT-SKIP-UNLISTED-MID 合併時生效。合併前只有片頭時段有例外，片中照本條停止。 | TLC 的 invariant 檢查通過。TLC 也檢查略過後的例外：(1) 按了片頭的略過以後收到清單外的 id，正片照常開始。(2) 按了片中時段的略過以後、正片接著播之前收到清單外的 id，正片照常接著播（DEF-YT-SKIP-UNLISTED-MID）。(3) 片頭按了略過，之後片中時段沒有按略過時收到清單外的 id：停止。(4) 沒有按略過時，清單外的 id 仍然停止。 | FORMAL-ADS、DEF-YT-SKIP-UNLISTED-MID |
| REQ-FML-031 | 不跳過廣告：正片開始播之前，每則排定的廣告都是「播完」或「使用者按了服務允許的略過」。播放器自己不改變廣告的狀態（REQ-YT-022）。 | TLC 的 invariant 檢查通過。 | FORMAL-ADS |
| REQ-FML-032 | 略過：只有略過時間到了以後，略過的 action 才能發生。略過後，同一時段的下一則廣告不播（REQ-YT-081）。 | TLC 的 invariant 檢查通過。 | FORMAL-ADS |
| REQ-FML-033 | 失敗就停止：廣告的分段缺失或解碼失敗時，整部影片停止，之後沒有正片的分段交給 engine（REQ-YT-084）。不認得的 renderer、SSAP 也停止（REQ-YT-028）。有實際廣告的 `ad_break` 回應，依 Y-ADS-MIDROLL 合併前後處理（lead 確認，`wt/lead-build/lead-formal-ads.md`）： (a) Y-ADS-MIDROLL 合併前：停止（REQ-YT-083 第 1 版）。 (b) Y-ADS-MIDROLL 合併後：照 REQ-YT-083 第 2 版播廣告。廣告播完後，正片從片中的位置接著播。 (c) 合併後仍然停止的情況：有任何 1 則廣告不能播、有不認得的項目、`ad_break` 沒有答案。 FORMAL-ADS 照開工時 main 的行為建模，只含 (a)。(b) 與 (c) 在 Y-ADS-MIDROLL 合併後由另 1 個任務加進模型。 | (a)：FORMAL-ADS 的模型，TLC 的 invariant 檢查通過。 (b)、(c)：加進片中廣告播放的模型，TLC 的 invariant 檢查通過。 | FORMAL-ADS（(a)）、FORMAL-ADS-MIDROLL（(b)、(c)）[不確定：任務 ID 由 pm 在 Y-ADS-MIDROLL 合併時開] |
| REQ-FML-034 | `ad_break`：同一個時間位置最多詢問 1 次（lead 確認，`wt/lead-build/lead-formal-ads.md`）。 (a) 1 次詢問最多 2 個 HTTP 請求。第 1 個請求沒有收到回應時，再送 1 次。2 次都沒有回應時，停止（REQ-YT-028）。 (b) 收到回應以後，不再送請求。這個時段有答案以後，使用者往回跳、再播過這個位置，也不再詢問。 (c) 回應只有預測時，照常播放（REQ-YT-083）。 (d) 正片開始播以後，正片 stage 重取的回應才出現片頭廣告的位置時，不詢問（REQ-YT-083 第 (3) 點，lead 決定 240 第 3 點 (c)）。 模型：1 個 `Ask` action 代表 1 次詢問。重試用 1 個非決定的結果表示：有回應或沒有回應。HTTP 請求數不放進狀態。 | TLC 的 invariant 檢查通過：每個時間位置的 `Ask` 最多 1 次。 | FORMAL-ADS |
| REQ-FML-035 | liveness：分段都送到、沒有失敗、沒有停止的情況時，正片最後會開始播。公平性假設：分段的送達是 WF。 | TLC 的 temporal property 檢查通過。 | FORMAL-ADS |
| REQ-FML-036 | 廣告期間的跳轉 action（拖曳進度條、左右鍵、數字鍵）不改播放位置（REQ-YT-081，使用者要求（lead 確認，`wt/lead-build/reply-formal-req.md`））。 | TLC 的 invariant 檢查通過。 | FORMAL-ADS |

## 5. 播放器（FORMAL-PLAYER）

規格：`docs/formal/player.tla`、`player.cfg`、`player.md`。範圍：續載的 continuation、續播位置、視窗與全螢幕、`Esc`、`Q`、Netflix 租約。對應的 REQ 在下面每條寫出。

| REQ-ID | 敘述 | 驗收條件 | 里程碑 |
|---|---|---|---|
| REQ-FML-040 | 續載：沒有 token 時不送下一頁。同一個 token 不送 2 次。卡片的續載只用卡片的 token，不用標籤的 token（REQ-YT-046、062、130）。另外 2 點（使用者要求，DEF-YT-HOME-MORE（lead 確認，`wt/lead-build/reply-formal-req.md`））：(a)「沒有更多影片」的提示只在沒有卡片的 token 時顯示。有卡片的 token 時不顯示。(b) 不漏頁，不重複：每 1 頁的卡片只加 1 次，送出的頁照 token 的順序。 | TLC 的 invariant 檢查通過。 | FORMAL-PLAYER |
| REQ-FML-041 | 續播位置只來自服務的回應，沒有時從頭播（REQ-YT-093）。 | TLC 的 invariant 檢查通過。 | FORMAL-PLAYER |
| REQ-FML-042 | 視窗與全螢幕：YouTube 的播放開始時是一般狀態或記住的最大化，不是全螢幕（REQ-YT-120）。切換全螢幕 2 次後，回到原本的狀態與大小（REQ-PLAY-041、REQ-YT-121）。YouTube 播放中切全螢幕，不改播放畫面記住的狀態（REQ-YT-122）。 | TLC 的 invariant 檢查通過。 | FORMAL-PLAYER |
| REQ-FML-043 | `Esc` 與 `Q`：YouTube 播放時，`Esc` 不結束播放，只關選單或退出全螢幕（REQ-YT-121）。Netflix 與 Disney+ 的播放照 REQ-BRW-024。`Q` 在播放中回到開始播放前的畫面，在選片畫面結束 omniplay（REQ-UX-101 (d)）。選片畫面的輸入框有焦點時，`Q` 是打字，不結束（REQ-BRW-030）。YouTube 播放的 `Backspace` 結束播放，文字輸入框有焦點時是刪字（REQ-YT-121）（lead 確認，`wt/lead-build/reply-formal-req.md`）。 | TLC 的 invariant 檢查通過。 | FORMAL-PLAYER |
| REQ-FML-044 | Netflix 租約：播放只在持有租約時進行。結束播放時，先釋放 license，再回到畫面（REQ-BRW-024）。播放結束後租約最後會歸還（liveness，公平性假設寫在說明檔）。 | TLC 的 invariant 與 temporal property 檢查通過。 | FORMAL-PLAYER |

## 決定紀錄

| 主題 | 結論 | 來源 |
|---|---|---|
| TLA+ 形式化規格 | 工作流、廣告、播放器 3 份規格，用 TLC 檢查，CI 只在 linux 跑，`tla2tools.jar` 固定版本與 sha256。每份附說明檔與 action 對應表。反例轉成回歸測試。先用工作流規格重現 nfperf.lock 的反例，驗過修正後才改 `tools/lowload.sh`（REQ-FML-001～044） | lead 決定 225（`wt/lead-build/formal-tla.md`） |
