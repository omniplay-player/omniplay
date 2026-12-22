# DEF-PAUSE-EXPIRE：長時間暫停後繼續播放失敗

- 日期：2026-12-22
- 交接單：`wt/lead-build/pause-expire-triage.md`
- 範圍：讀程式（main `e16b89cd`）、文件、使用者 omniplay-dev 的 log（只讀，過濾 token 類字串）。
- main 和使用者的 `9b4b6a49` 相比，`src/` 只差詳細頁與預告的檔案。播放路徑相同。沒有送 Netflix 請求，沒有改 main，不用租約。

## 1. 結論

- **原因不是暫停的長度，是從取得授權算起的時間。** 同一次播放暫停了 2 次。第 1 次暫停約 7.8 小時，繼續播放正常。第 2 次只暫停約 4.3 小時，卻失敗了。第 1 次繼續播放時，距離取得授權約 7.9 小時。第 2 次約 12.4 小時。
- 所以 license 的 key 與 CDN URL 都有固定的有效時間，長度在 8.1～12.4 小時之間（**[推論]**，只有這 1 次播放的資料）。
- **omniplay 一次播放只取得 1 次 manifest 與 license，之後不檢查也不更新。** 暫停時沒有計時，繼續播放時也沒有檢查。過期後的 2 個訊號（CDM 回 no key、CDN 回 403）都當成一般錯誤處理：前者是「解碼失敗」，後者是「網路中斷」。
- 畫面的 2 則訊息都沒有說出原因，「網路中斷，按播放鍵重試」也不會成功，因為重試仍用同一組過期的 URL。
- Disney+ 的程式結構相同（只取得 1 次 playlist 與 license，沒有更新），所以有同樣的風險。有效時間不明。

## 2. log 的時間線

使用者的 log 第 3240～4019 行，movieId 81642108（每集 1422 秒）。`epoch` 是 Unix 秒，下表只寫相對時間。

| 播放時間 `t`（秒） | 事件 | 距離取得授權 |
|---|---|---|
| 0 | `manifest ok`、`license ok: 2 usable key(s)`、第 1 個畫面 | 0 |
| 562 | 暫停（`pos=561`）。30 分鐘後送 `engage`、`stop` | 0.16 小時 |
| 28500 | 繼續播放，送 `start`。之後播到 1328 秒，中間有 1 次跳轉（需要下載新的片段），全部正常 | 7.92 小時 |
| 29135 | 暫停（`pos=1328`）。30 分鐘後送 `engage`、`stop` | 8.09 小時 |
| 44586 | 繼續播放。片段 665～667 的 `DecryptAndDecodeFrame` 都是 status 2（no key），停止播放 | 12.39 小時 |
| 44586 之後 | `license released`。CDN 的 range GET 重試 3 次都是 HTTP 403，顯示「網路中斷，按播放鍵重試」 | 12.39 小時 |

- 第 1 次暫停 7.76 小時沒有問題，第 2 次暫停 4.29 小時失敗。所以只看暫停長度的條件不能解釋這次失敗。
- 2 次暫停都送了 `stop`，所以 `stop` 事件也不是原因。
- 片段 665～667 在暫停前已經下載到記憶體，所以先出現 no key，之後要下載新片段時才出現 403。

## 3. 有效時間的欄位（只記名稱）

| 項目 | 欄位或來源 | omniplay 有沒有讀 |
|---|---|---|
| manifest 的有效時間 | manifest 頂層 `expiration`（Unix 毫秒）。`docs/player/msl.md` 8.4 節寫「manifest 快取到這個時間」 | 沒有。`nfsource.rs`、`netflix.rs` 都不讀 |
| CDN URL 的有效時間 | URL 本身（query 不讀，也不記）。**[推論]** 和 manifest 的 `expiration` 相關，沒有驗證 | 沒有 |
| license 的有效時間 | 在 Widevine license 訊息內（不讀，不印）。CDM 用 `OnExpirationChange(session_id, new_expiry_time)` 通知 host | 沒有。`cdm/shim.cpp` 144 行的 `OnExpirationChange` 是空函式 |
| key 的狀態 | CDM 用 `OnSessionKeysChange` 通知，`kExpired` 是 2 | 只在取得 license 時讀 1 次（`netflix.rs` 229 行）。只有設 `NFPLAY_DEBUG` 才印出變化 |
| license 續期 | CDM 的 `OnSessionMessage` 類型 `kLicenseRenewal`（1） | 沒有送。CDM 的計時器只在等待 promise 時觸發（`cdm.rs` 285、294 行），播放中不觸發 |
| MSL license 回應 | `licenseResponseBase64`、`links.releaseLicense.href` | 只讀這 2 個。沒有期限欄位的紀錄 |

## 4. 程式的流程

| 步驟 | 內容 | 位置 |
|---|---|---|
| 開始播放 | `open_title` 取得第 1 份 manifest，串流 URL 從這份來。引擎的 CDM 執行緒再用 `negotiate` 取得第 2 份 manifest 與 license | `src/netflix.rs` 323～352 行、242～253 行 |
| license 只取得 1 次 | `licensed` 呼叫 `get`（license）1 次，再跑 `cdm_loop`，最後 `release` 1 次 | `src/engine.rs` 2857～2881 行 |
| 下載的 URL 固定 | 下載執行緒啟動時拿到 `Vec<Track>`，之後不換。sidx 快取的 key 也是 URL | `src/engine.rs` 926～944 行、2073 行 |
| 暫停 | 只停止播放時鐘。沒有計時，沒有檢查 license。進度事件照 B0 3.2 節：30 分鐘後送 `engage`、`stop`，繼續時送 `start` | `src/ui.rs` 736 行、`src/events.rs` 26 行、266～291 行 |
| no key | 當成解碼錯誤。連續 3 個片段失敗就停止播放，訊息「影片連續 3 個片段解碼失敗」 | `src/engine.rs` 3135～3147 行 |
| 403 | 當成網路錯誤，重試 3 次後暫停，訊息「網路中斷，已暫停播放」。按播放鍵重試仍用同一個 URL | `src/engine.rs` 2097～2103 行 |
| 現有的重新開始機制 | E123 的重試：先結束舊的引擎（release 1 次），再用新的 manifest 與 license 開始播放。不會有 2 個引擎同時存在 | `src/browse.rs` 4775～4815 行（`retry_play`）、3929 行（`retry_work`），`src/ui.rs` 2094 行（`omniplay play`） |

## 5. Disney+（只看程式）

- `disney_play::open` 在開始時取得 1 次 `mediaPayload` 與 playlist（`hls::open`），`DisneyLicense` 取得 1 次 license。播放中都不更新。
- 下載、解密、錯誤處理走同一個 `engine.rs`。過期時會出現相同的 2 則訊息。
- 會不會過期、多久過期，程式與文件都沒有紀錄（**[不確定]**）。存取 token 會自動換新（`disney_auth`），但它只用在請求，不影響已經取得的 license 與 playlist。
- 修正的觸發條件（no key、403）不分服務，所以 Disney+ 一起受惠。主動檢查（第 6 節的條件 A）只有 Netflix 有 `expiration` 可以用。

## 6. 修正方向

照 lead 的方向。詳細的範圍與驗收寫在修正交接單 `wt/lead-build/pause-expire-fix.md`。

- 繼續播放時（暫停後按播放），符合下列任一條件，就重新開始播放：
  - A：已經過了 manifest 的 `expiration`，或 CDM 通知的 license 到期時間（主動，不等錯誤）。
  - B：播放中出現 no key 或 CDN 403。條件是這次播放之前已經成功解出畫面或下載過片段。開始播放時就出現的 no key 或 403 照舊是錯誤。
- 重新開始播放用 E123 重試的機制：
  - 先結束舊的引擎，release license。
  - 再取得新的 manifest 與 license，從原本的位置繼續。音軌與字幕保持相同。
- 這些都是網頁版本身會送的請求（manifest、license、release、進度事件），不加新的請求種類（決定 74）。不送 license 續期。
- 1 次播放最多重新開始 1 輪。失敗時才顯示錯誤，訊息寫原因，例如「播放授權已過期，重新取得失敗。請關閉視窗後重新播放。」
- 網頁版長時間暫停後會不會自動恢復：**[待觀察]**。是否列為驗收，以 qa 的觀察為準。

## 7. 要不要重現

- 不建議重現真正的過期。過期要 8～12 小時，這段時間會占住 Netflix 播放名額。
- 改用 2 種方法驗證：
  - 單元測試與假資料：用注入的變數產生 no key、403 與「已過期」，檢查重新開始的流程。
  - qa 短租約（約 5 分鐘）：用注入的變數讓繼續播放時判定為「已過期」。檢查舊 license 先 release、新的 manifest 與 license 成功、從暫停的位置繼續、同時只占 1 個名額。
- 有效時間的實際長度：修正後，log 會寫 manifest 與 license 剩下的秒數（第 3 節的 2 個欄位，只寫秒數）。之後使用者的一般播放就能累積資料，不用另外重現。
