# UX-REMIND-BILLBOARD：主打區鈴鐺的初始狀態

來源：REQ-UX-082、lead 技術段落（issue #588）。

主打區的片還沒上線時有提醒鈴鐺。鈴鐺的初始狀態照服務給的 `inRemindMeList`。

| `inRemindMeList` | 鈴鐺文字 | 按下後 |
|---|---|---|
| true | 已設定提醒 | 取消提醒 |
| false | 提醒我 | 設定提醒 |
| 沒有欄位 | 提醒我 | 設定提醒 |

- 資料：主打區原本的那 1 次 Falcor `videos` 請求多 1 條路徑 `["videos", [<id>], "inRemindMeList"]`。請求次數不變。
- 按下後，`AddReminder` 或移除的回應（`Reminders::state`）優先於初始狀態。
- 已上線的片沒有鈴鐺，不變。
- Pinot 的主打區節點沒有提醒欄位，不讀。主打區的片 id 仍走上面那次 Falcor 請求，所以 Pinot 首頁也有初始狀態。
