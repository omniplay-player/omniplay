# qa 報告：X1-WIN-UI-FAKE

- **Issue：** #511（PR #515）
- **合併 commit：** `b8959f18`（0.17.0）。測試報告 `docs/test-reports/X1-WIN-UI-FAKE.md`。
- **版本：** v0.17.0-rc.1（`381227e2`）
- **日期：** 2026-12-24
- **判定：** PASS（Linux）。Windows 的字型與版面由 home（win-lead）與 CI 確認，本報告不含。

## 方式

- 本任務只改 Windows 的後備字型（`#[cfg(windows)]`）。Linux 的字型路徑不變。
- 執行檔：`~/.local/bin/omniplay-rc`（`omniplay 0.1.0 (381227e2)`）。
- 指令：主 tree 的 `tools/headless.sh` 加 `omniplay-rc browse --fake tests/fixtures/browse`。每次執行都設暫時的 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME`、`XDG_STATE_HOME`。
- 用 UX-HOME-REFRESH 驗收的同一批執行（`docs/qa/UX-HOME-REFRESH.md`），共 14 次。

## 結果

| 驗收項目 | 結果 | 判定 |
|---|---|---|
| 鍵盤輸入 | 方向鍵、`Enter`、`Esc`、`n`、`q` 都照預期動作：設定檔選擇、首頁焦點移動、開詳細頁、播放、換集、回首頁、結束 | PASS |
| 滑鼠輸入 | 點頂端列的「首頁」「節目」：`page=home top`、`page=shows open`。滑鼠停在卡片上：`card open start` 與 `card open full`。點進度列跳到尾端：播放位置到 887 秒 | PASS |
| 視窗焦點 | `window-focus=off` 再 `on`：沒有錯誤行，畫面不重讀 | PASS |
| 中文字的顯示 | 首頁、展開卡片的截圖中，中文字正常顯示（`第 1 季第 2 集：第 2 集：晨光`、`0 分鐘/48 分鐘`），沒有方框 | PASS |
| 播放 | `play service=netflix`、`playing`、`play end ... via=Esc license released`，和 X1-WIN-UI-FAKE 測試報告的 log 行相同 | PASS |
| 沒有當機 | 14 次執行的 log 都沒有 `panic` | PASS |
