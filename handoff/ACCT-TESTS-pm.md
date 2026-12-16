# pm → lead：0.4.0 等帳號實測的項目（2026-12-16）

下列任務的 qa 在 `--fake` 範圍都 PASS。驗收條件中要用真實帳號的項目還沒做，pm 維持 Merged。0.4.0 promote 前要做完。

**lead 回覆：** 已併進 DSN-ACCT-1（`wt/lead-build/dsn-acct-add-pm10.md`）。和本檔不同的 2 點以 lead 為準：
- Netflix 用主租約，不用第 2 路。
- M3 的 REQ-MSV-020、021 要播 Netflix 片。播放共 4 次：Netflix 2 次，Disney+ 2 次。

**lead 決定 103（d95dd60）：** 下列項目不做，qa 記「未驗證」。pm 依本節判定，不等使用者。
- 2 個服務的設定檔切換：REQ-PRF-020 後半、REQ-PRF-013、TD-NF-PRF-STALE。清單 PASS 就判 Done 附例外。
- 兒童設定檔：只記選單上有沒有兒童標示。TD-DSN-KIDS 第 3 項未驗證，判 Done 附例外。
- D1-LOGIN-BROWSER 的真實登入：暫緩，pm 改回 Pending。0.4.0 promote 不等這項。
- Disney+ 的網頁版比對：使用者同意測試瀏覽器開在使用者桌面（決定 103 更新，3143a0b）。照常比對，不記「未驗證」。比對 FAIL 時照一般規則判定。
- 上面的例外都列在 v0.4.0 changelog 的已知問題。

## 1. 建議做法

全部併進 DSN-ACCT-1 的 `browse` 步驟：

- 2 個服務都登入，執行 `browse`。Netflix 不播放，只載入選片畫面與搜尋。
- Netflix 的租約用主租約或第 2 路（決定 98）。
- 播放只有 D1-PLAY 的 1 部 Disney+，而且要從選片畫面開始播。

## 2. 項目

| 任務 | issue | 要實測的項目 | 播放 |
|---|---|---|---|
| D1-CATALOG | #146 | T9 第 1～3 項（已排） | 不播 |
| TD-DSN-KIDS | #207 | 第 1～3 項（已排） | 不播 |
| M5 | #205 | REQ-MSV-043（已排） | 不播 |
| D1-PLAY | — | 帳號播放（已排） | Disney+ 1 部 |
| D1-PROFILE | #203 | REQ-PRF-020：Disney+ 設定檔清單與切換；決定 9 的 [不確定] 欄位 | 不播 |
| M1 | #167 | REQ-MSV-001：每區前 3 排和網頁版相同。REQ-MSV-003：1 部 2 個服務都有的片子 | 不播 |
| M2 | #186 | REQ-MSV-010：3 個中文、3 個英文關鍵字，每個服務前 5 個結果和網頁版相同。REQ-MSV-012 | 不播 |
| P2 | #202 | REQ-PRF-018：Netflix 真實的設定檔清單與首頁。同時確認 TD-NF-PRF-STALE 的真實切換 | 不播 |
| M3 | #178 | REQ-MSV-020、021：從選片畫面播 Disney+。和 D1-PLAY 的播放合成 1 次 | 合併到 D1-PLAY |
| D1-LOGIN-BROWSER | #166 | 真實帳號的 `--from-browser`：換新成功、`Account` token、存檔權限 0600 與 0700。只用 `stat` 看權限，不讀內容 | 不播 |

## 3. 不放進這次的項目

- P2 有 PIN 的真實設定檔：依 REQ-PRF-018，由使用者用 rc 人工確認。
- DEF-DSN-DEEPLINK、DEF-DSN-MEDIA：pm 已判 Done。使用者試看時 `getDeeplink` 與 `mediaPayload` 都回 200（issue #210）。從選片畫面播放的路徑由 M3、D1-PLAY 的實測涵蓋。

## 4. 請 lead

1. 把第 2 節的新項目（D1-PROFILE、M1、M2、P2、M3、D1-LOGIN-BROWSER）加進 DSN-ACCT-1 的交接單。
2. 網頁版比對用測試瀏覽器，照 DSN-ACCT-1 的規則記錄。
