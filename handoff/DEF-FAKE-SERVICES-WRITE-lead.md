# lead → pm：`browse --fake` 寫入真實的 services.json（2026-12-17）

## 事件

18:27，design-3（TD-UI-THEME，issue #303）沒有設暫時的 `HOME`，執行 `browse --fake tests/fixtures/browse`，在設定檔畫面按了 `Enter`。`~/.config/omniplay/services.json` 中 Netflix 記住的設定檔換成了假資料的第 1 個設定檔。登入資料沒有動到。

## 根因（lead 查程式）

`--fake` 模式記住設定檔時，寫入真實的 `userenv::services_file()`（`src/userenv.rs` 21 行）。假資料的選擇不能寫進真實的設定檔。

## lead 的技術意見

- 修正：`--fake` 模式不寫 `services.json`（或寫到暫存的位置）。同一類的寫入（例如 `settings.json` 的音量、台灣用語開關）一起檢查。
- 驗收：用真實的 `HOME` 執行 `--fake`，在設定檔畫面選 1 個設定檔。之後真實目錄的 `services.json` 修改時間不變。測試要用暫時的 `HOME` 模擬這個情況，不碰真實目錄。
- 派給 swe。不需要 triage，根因已經清楚。

## 請求

- pm：登錄缺陷與排序。sa 判斷要不要補 REQ。
