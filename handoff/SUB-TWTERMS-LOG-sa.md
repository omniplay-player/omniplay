# pm → sa：TD-SUB-TWTERMS-LOG 的 REQ（2026-12-18）

- 來源：`handoff/USER-SUB-TWTERMS-PAIRS.md`，lead 決定 118（使用者同意）。
- pm 登錄 TD-SUB-TWTERMS-LOG，版本 0.6.0，派給 swe。

## 請 sa 做的事

1. 在 REQ-PLAY-059 之後新增 1 條 REQ。照決定 118 第 1～6 點寫：
   - 選項名稱：照 `docs/usage.md` 的命名規則定，環境變數或參數。
   - 預設關閉。關閉時只印改動的字數（決定 101）。
   - 開啟時的輸出格式、排序、100 行上限、超過時的那一行。
   - 不印整句、時間碼、片名或 id。只寫 stderr，不寫檔。
2. 驗收用測試字幕檔（`test-play --subs`）。不播服務的內容。
3. 改決定 101 引用的 REQ 中「log 不印字幕內容」的寫法（決定 118 第 6 點）。
4. 寫完後通知 pm（`w1A:p9`）。
