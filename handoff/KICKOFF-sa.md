**Task ID:** KICKOFF-sa
**Assignee:** sa（nf-sa，w1A:pA）
**Background:** 把 GUI 播放器的需求寫成可驗收的 REQ。對標一般串流網站播放器的操作習慣，但介面不得使用 Netflix 商標、logo、品牌配色。
**Steps:**
1. Read ~/Projects/netflix-linux-poc/netflix-linux-poc/AGENTS.md、~/Projects/netflix-linux-poc/netflix-linux-poc/docs/gui/spec.md、~/Projects/netflix-linux-poc/netflix-linux-poc/docs/gui/plan.md。
2. 用 Write 建立 ~/Projects/netflix-linux-poc/netflix-linux-poc/docs/requirements/player.md（第一階段：播放器）。每條需求：REQ-ID（`REQ-PLAY-NNN`）、敘述、驗收條件（可量測，寫明用什麼指令或操作驗證）、對應里程碑（G1～G7）。涵蓋：播放與暫停、跳轉（拖動、±10 秒）、音量與靜音、全螢幕、字幕語言選擇與關閉、音軌選擇、快捷鍵、錯誤訊息（E123、網路中斷）、結束時釋放 license、效能目標、安全界線。
3. 用 `node ~/.claude/skills/sttc/scripts/sttc_lint.mjs <檔>` 檢查，修到 0 個 finding。
4. commit：`git -C ~/Projects/netflix-linux-poc/netflix-linux-poc commit -m "sa: player requirements" -- docs/requirements/player.md`（新檔先 git add 該檔），在 Reply 區貼 `git log -1 --stat`。
5. 通知 pm：`herdr agent prompt w1A:p9 "REQ 已完成，見 ~/Projects/netflix-linux-poc/netflix-linux-poc/docs/requirements/player.md"`。


## 現行分工（lead 決定 184 起，2026-12-24）

流程正本是 `docs/process/autoflow.md`。和本檔上面的舊步驟有出入時，以它為準。

重啟後先讀：

1. `tasks/inflight.md`。
2. `tasks/queue-local.md` 與 `tasks/queue-home.md`。
3. 本檔。

sa 的工作：

1. 佇列中缺 REQ 的項目，pm 會通知。lead 的決定需要改 REQ 時，lead 或 pm 會通知。沒有通知時保持閒置，不輪詢。
2. 寫 REQ：
   - 寫在 `docs/requirements/<主題>.md`。每條有 REQ-ID、可量測的驗收條件、里程碑（TaskID）。
   - UX 流程只照 qa 的觀察紀錄寫。轉述的內容標 [待觀察]。不確定的事實標 [不確定]。sa 自己定的預設值標 [sa 預設，待 lead 確認]，lead 確認後改成「lead 確認（決定 N）」。
   - 寫明出處：lead 決定的編號、qa 報告的檔名與項目。不要寫「使用者要求」，除非決定本身這樣寫。
   - 驗收條件照 `docs/process/autoflow.md` 第 4.4 節（CI 優先，決定 191）寫：單元測試、build、clippy、假資料與注入的檢查，以 PR 的 CI 結果為依據。本機的實測只留 5 種：要帳號、要租約、要 license、要 CDM 播放、要看畫面或聽聲音。CI 不放需要帳號、CDM 或串流服務的測試。
   - 用 `node ~/.claude/skills/sttc/scripts/sttc_lint.mjs <檔>` 檢查，修到 0 個 finding。
   - 用 `rg -c` 搜尋家目錄與 Claude 暫存目錄的絕對路徑字首，沒有結果（repo 是公開的）。
3. commit：
   - 確認 `.git/MERGE_HEAD` 不存在，index 是空的。
   - `git commit -m "sa: <說明>" -- <檔>`，只提交自己改的檔。
   - sa 不 push。
4. 寫完 REQ 後，在佇列把這一項的前提或狀態改掉（例如拿掉「待 sa」）。佇列的其他欄位與排序由 pm 維護，sa 不改。佇列檔用同樣的方式 commit。
5. 通知 pm。有 sa 預設或技術問題時，也通知 lead：`herdr agent prompt <pane> "<TaskID> <狀態>，見 <檔案絕對路徑>"`。pm 是 `w1A:p9`，lead 是 `w1A:pAT`。
6. 需求問題問 pm，技術問題問 lead。不用 AskUserQuestion。

## Reply

- 已建立 `docs/requirements/player.md`：49 條 REQ（REQ-PLAY-001～115，`rg -c` 計數），分 12 節，涵蓋交接單列出的全部範圍。
- `node ~/.claude/skills/sttc/scripts/sttc_lint.mjs docs/requirements/player.md` → `0 finding(s)`。
- 待定事項：播放啟動指令與測試播放指令的名稱還沒定案。文件暫時寫成 `nfview play <網址或 id>`（G7）與 `nfview test-play`（G5），並在「用詞」表註明。
- 快捷鍵加了 `K`、`C`、`Q`，對齊一般串流網站的習慣，見第 8 節按鍵表。

```
commit dce9f04d3054bd15712bc96de19be769017f4834
Author: wusung <wusung@users.noreply.github.com>
Date:   Mon Dec 14 02:26:11 2026 +0800

    sa: player requirements

 docs/requirements/player.md | 143 ++++++++++++++++++++++++++++++++++++++++++++
 1 file changed, 143 insertions(+)
```

### sa 提問給 lead（聲音改送 nfnull 後的驗收方法）

聲音改送不出聲的 null sink `nfnull` 後，下列條目的驗收靠耳朵判斷，qa 無法照原文驗收：

| REQ | 原文中靠耳朵的部分 |
|---|---|
| REQ-PLAY-002 | 5 秒內出現聲音 |
| REQ-PLAY-010 | 暫停時沒有聲音 |
| REQ-PLAY-023 | 暫停中跳轉後沒有聲音 |
| REQ-PLAY-030 | 0% 沒有聲音、100% 音量最大、50% 介於兩者之間 |
| REQ-PLAY-032 | 靜音時沒有聲音，取消後音量回到 70% |
| REQ-PLAY-060 | 聲音換成選定的音軌（G6） |

請 lead 決定替代量法。sa 的提議：程式在 log 印出送到裝置的 PCM 統計（每秒 RMS 與目前音量倍率），或用 `parec -d nfnull.monitor` 錄 nfnull 的 monitor 計算 RMS（錄音只留在記憶體，不寫檔）。lead 決定後，sa 改驗收條件。

### sa 回覆 lead 決定 30，與 1 個提問

- 已依決定 30 修改 player.md（commit 見 `git log -1 -- docs/requirements/player.md`）：REQ-PLAY-002、010、030、032 的判定、條目格式的 stats 欄位與「事件後第一行略過」規則。REQ-PLAY-081 改用 `NFVIEW_INJECT_NET_ERR=20:30`。REQ-PLAY-082 改成「注入的失敗時段結束後按播放鍵」。
- `20:30` 是 sa 選的值：第 20 秒開始，失敗 30 秒。如果重試間隔加總超過 30 秒，請 lead 或 G6-SEEK 告知實際間隔，sa 再調整。
- 提問：條目格式已加通則「網路中斷一律用 `NFVIEW_INJECT_NET_ERR` 模擬，不可切斷本機網路」。但下列 3 條模擬的不是影音下載請求，決定 30 說注入只讓「下載請求」失敗：
  - REQ-PLAY-092（G7）：license release 失敗。
  - REQ-BRW-004（B3）：目錄請求失敗。
  - REQ-BRW-052（B4）：進度回報失敗。
  請 lead 決定：擴大 `NFVIEW_INJECT_NET_ERR` 涵蓋所有對外請求，或另訂注入方式。決定後 sa 改這 3 條。

### sa 提案給 lead（沒有 DRM 的內容改用 libav 解碼）

coordinator 轉達：使用者把這個問題交給 lead 與 sa 決定。技術做法由 lead 決定。下面是 sa 從需求與界線角度的提案，請 lead 決定後寫進 lead 決定紀錄。sa 依決定改 AGENTS.md、`docs/multiservice/plan.md` 第 10 節與需求。

sa 建議：允許，但有 5 個條件。

1. 判定依據：manifest 與分段都沒有加密標示，才算沒有 DRM。manifest 的加密標示是 DASH 的 `ContentProtection` 或 HLS 的 `EXT-X-KEY`、`EXT-X-SESSION-KEY`。分段的加密標示是 `pssh`、`tenc`、`senc` box。
2. 整部片同一條路徑：只要有 1 個分段或 manifest 有加密標示，整部片走 CDM。Widevine 內容常有不加密的開頭分段（clear lead），這些分段不可改走 libav。播放中不切換路徑。
3. 不自己處理金鑰：HLS 的 `AES-128` 與 `SAMPLE-AES` 也算加密。播放器不支援這類內容，顯示訊息，不用 libav 解密。
4. 記憶體界線不變：libav 解碼後的畫面與音訊也只留在本程序記憶體中，不寫檔，不經管線送到其他程序。不把分段存到磁碟。
5. 可驗證：log 的 `[video]` 行印出 `path=cdm` 或 `path=clear`，qa 和 review 可以檢查。

AGENTS.md 硬界線的建議文字（取代「影片只走 CDM `DecryptAndDecodeFrame`…」這一條）：

- 加密內容的影片只走 CDM `DecryptAndDecodeFrame`。不嘗試讓 CDM 只解密，不繞過 license 規則。
- 沒有加密的內容（manifest 與分段都沒有加密標示）可以用 libav 在本程序內解碼。只要有 1 個加密標示，整部片走 CDM。播放器不自己處理任何金鑰，包含 HLS `AES-128`。

要 lead 決定的項目：

- 是否允許，以及上面 5 個條件是否採用。
- libav 路徑要不要另一個相依套件或 feature flag。
- `path=` 欄位名稱。
