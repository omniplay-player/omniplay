# qa 報告：UX-REMIND-BILLBOARD

- **Issue：** #588（PR #611）
- **合併 commit：** `6fa3392a`（0.20.0）。測試報告 `docs/test-reports/UX-REMIND-BILLBOARD.md`。
- **執行檔：** main `055044a4`，用 `git archive` 取出後 build。
- **日期：** 2026-12-24
- **判定：** PASS（假資料）。主打區鈴鐺的初始狀態照 `inRemindMeList` 顯示。

## 方式

- `browse --fake`，暫時的 HOME 與 XDG 目錄，Netflix 設定檔先選 #1。視窗用主 tree 的 `tools/headless.sh`。
- 假資料：複製 `tests/fixtures/browse`，把 `home-ux.json` 的主打片換成 `billboard-variants.json` 的 3 個變體。
- 截圖只在本機檢查，沒有放進 repo。

## 結果

| 變體 | `inRemindMeList` | 主打區的按鈕 | 結果 |
|---|---|---|---|
| `not_playable_remind_on` | true | 「已設定提醒」「更多資訊」 | PASS |
| `not_playable_remind_off` | false | 「提醒我」「更多資訊」 | PASS |
| `not_playable` | 沒有欄位 | 「提醒我」「更多資訊」 | PASS |

- true 的變體點「已設定提醒」：`remind send add=false via=billboard`，0.5 秒後 `remind done add=false on=false`。按下後送的是取消，符合設計文件。
- 3 個變體都沒有「播放」。

## 單元測試

- 指令：`cargo test --release --locked --lib -- billboard_remind_first_state billboard_in_remind_list`，都通過（和 UX-SKIP-NF 的測試一起跑，`26 passed; 0 failed`）。
- 涵蓋：
  - `videos_graph` 的主打區路徑多了 `inRemindMeList`，請求次數不變。
  - `billboard_of` 讀到 true、false、沒有欄位 3 種。

## 其他觀察

- 3 個變體的 log 都是 `billboard service=netflix id=81005 buttons=info`，畫面卻有 2 個按鈕。UX-REMIND 的報告已記錄這一點，這次沒有改。
