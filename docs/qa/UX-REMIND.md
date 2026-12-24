# qa 報告：UX-REMIND

- **Issue：** #549（PR #554）
- **合併 commit：** `6393f8d6`（0.20.0）。測試報告 `docs/test-reports/UX-REMIND.md`。
- **執行檔：** main `1d9694bb`，用 `git archive` 取出後 build。
- **日期：** 2026-12-24
- **判定：** PASS（假資料）。issue 驗收 1～5 都通過。REQ-UX-082 驗收 (6) 的帳號實測沒有做，見最後一節。

## 方式

- `browse --fake tests/fixtures/browse`，暫時的 HOME 與 XDG 目錄，Netflix 設定檔先選 #1。視窗用主 tree 的 `tools/headless.sh`。
- 假片：搜尋「提醒測試」，得到 89971（未上線）、89972（未上線、已設定）、89973（已上線）。
- 截圖只在本機檢查，沒有放進 repo。

## 結果

| 驗收 | 步驟 | 結果 |
|---|---|---|
| (1) 未上線的片 | 開 89971 | PASS。按鈕列：播放、鈴鐺、加入清單（`buttons=play;remind;mylist`） |
| (1) 已上線的片 | 開 89973 | PASS。按鈕列：播放、加入清單，沒有鈴鐺 |
| 說明文字 | 滑鼠停在鈴鐺 | PASS。89971 顯示「提醒我」，89972 顯示「已設定提醒」 |
| (2) 點 2 次 | 89971 點鈴鐺 2 次 | PASS。`remind send add=true` → 0.5 秒後 `remind done add=true on=true`，鈴鐺有點。再點：`add=false` → `on=false` |
| 鍵盤 | `→` 移到鈴鐺，按 `Enter` | PASS。`details focus=remind`，鈴鐺有外框。`Enter` 送出 `remind send add=true` |
| (3) 請求失敗 | `--fake-fail remind:0:60` | PASS。`error remind add=true ms=500 (…)`，鈴鐺回到「提醒我」，底部 1 行「提醒沒有更新：…」 |
| log 沒有片名與 id | `rg` | PASS。`[browse]` 的 remind 行沒有片名與 id。有 id 的只有 `[fake]` 與 `[ui] layout` 的開發用行 |
| REQ-UX-001 主打區 | `home-ux.json` 的主打片改成 `billboard-variants.json` 的 `not_playable` | PASS。主打區是「提醒我」與「更多資訊」，沒有「播放」 |
| (4) 不支援的服務 | 單元測試 `default_reminder_unsupported` | PASS。視窗沒有測，假資料的 Disney+ 沒有未上線的片 |
| 中性圖示 | 截圖 | PASS。鈴鐺是白色線條，灰色圓框 |

## 單元測試

- 指令：`cargo test --release --locked --lib`，只跑本任務新增的 10 個測試。都通過（和 UX-NAV-NEW、UX-NAV-LANG 的測試一起跑，`33 passed; 0 failed`）。
- 涵蓋：請求本文的鍵與值（`reminder_requests_and_answers`）、`isInRemindMeList` 的解析（`reminder_answer_parse`）、沒有 `isPlayable` 時當作已上線（`details_without_reminder_fields`）、失敗時還原、鍵盤與點選。

## 其他觀察

- 按鈕列沒有「評分」。詳細頁本來就沒有評分按鈕（例如 81014 的按鈕列只有播放與加入清單），不是這次的退步。
- 失敗時底部的文字含英文的錯誤原因：「提醒沒有更新：catalog: network error (3 retries failed)」。
- 主打區的 log `billboard service=netflix id=81005 buttons=info` 只寫 `info`，畫面卻有「提醒我」與「更多資訊」。log 和畫面不一致。

## 沒有做的項目

- REQ-UX-082 (6)：用租約在 1 部未上線的 Netflix 片按 2 次，在網頁版確認狀態先變成已設定，再回到沒有設定。會短暫改變帳號的提醒清單，結束時和開始前相同。要做時向 lead 申請 Netflix 租約。
