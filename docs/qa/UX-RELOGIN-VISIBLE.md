# qa 報告：UX-RELOGIN-VISIBLE

- **Issue：** #565（PR #572）
- **合併 commit：** `68328537`（0.20.0）。測試報告 `docs/test-reports/UX-RELOGIN-VISIBLE.md`。
- **執行檔：** main `63acecfb` 與 `93940f2b`，用 `git archive` 取出後 build。
- **日期：** 2026-12-24
- **判定：** FAIL。Disney+ 啟動時登入失效又沒有快取時，Netflix 的片子載入後，看不到 Disney+ 的「登入已失效」列，鍵盤也移不到它的按鈕。其他項目 PASS。

## 方式

- 只用假資料：`browse --fake tests/fixtures/browse`，設 `NFVIEW_FAKE_AUTH_EXPIRED=<服務>`。
- 每個情況用暫時的 HOME 與 XDG 目錄。視窗用主 tree 的 `tools/headless.sh`。
- 有快取的情況：先正常執行 1 次，選 Netflix 設定檔 #1，產生目錄快取。
- 登入成功的情況：重新登入畫面開著時，在暫時目錄建立假的登入資料檔（`{}`）。
- 截圖只在本機檢查，沒有放進 repo。

## 結果

| 項目 | 步驟 | 結果 |
|---|---|---|
| (a) 有快取 | Netflix 失效，快取 6 秒前 | PASS。區塊標題下有「登入已失效　目錄取得時間 2026-12-24 13:41」與「重新登入（L）」。log `login expired service=netflix part=start` 1 行，`cache=fetched=… (2026-12-24 13:41)` |
| (a) 快取超過 7 天 | 把快取的 `fetched` 改成 8 天前 | PASS。附註改成「請重新登入 Netflix」，區塊沒有片子 |
| (a) Disney+ 沒有快取 | Disney+ 失效 | FAIL，見「問題」 |
| (a) Disney+ 有快取 | － | 沒有測。假資料的 Disney+ 沒有設定檔，log `read none: no remembered profile`，讀不到快取 |
| (b) 點按鈕 | `tap` 按鈕中心 | PASS。46 ms 後 `relogin open service=netflix id=- from=Home` |
| (b) 鍵盤 | 第 1 列按 `↑`，再按 `Enter` | PASS。`focus bar-relogin=netflix`，按鈕有外框。`Enter` 開重新登入畫面 |
| `L` 鍵 | Netflix、Disney+ 各 1 次 | PASS。`relogin open` 在 40 ms 內 |
| (c) 網路錯誤 | `--fake-fail disney.home:0:60` | PASS。`section=disney failed`，沒有 `login expired`，沒有這一列 |
| (d) 配色 | 截圖 | PASS。底色 `303030`、框線 `606060`，只用灰階。服務名稱是純文字 |
| REQ-MSV-041 取消 | `Esc` | PASS。`relogin cancel`，回到選片畫面 |
| REQ-MSV-041 `Q` | 重新登入畫面按 `Q` | PASS。Netflix、Disney+ 都在 1 秒內結束，結束碼 0 |
| REQ-MSV-043 | 按 `L` 後建立登入資料檔 | PASS。4 秒內 `relogin check service=disney via=mtime`、`lifted`、Disney+ 首頁重讀 3 列、`relogin ok`。那一列消失，沒有開始播放 |
| (e)～(h)、(j) | 單元測試 | 見「單元測試」 |

## 問題：Disney+ 沒有快取時看不到這一列

- 情況：`NFVIEW_FAKE_AUTH_EXPIRED=disney`，Disney+ 沒有快取，Netflix 正常。
- t=0.2 秒，Netflix 還沒載入，log 有 `layout expired bars=disney@48,318,…`。
- Netflix 的 11 列載入後，Disney+ 的區塊排在最後。
- 按 `↓` 12 次，焦點停在 Netflix 的最後 1 列（row 10），畫面下方沒有 Disney+ 的標題與這一列。
- 視窗加高到 1080 也一樣。最後 1 列下面是空的。之後 log 沒有再印 `layout expired`。
- 只有按 `L` 能開 Disney+ 的重新登入畫面。使用者看不到這一列，也不知道要按 `L`。
- REQ-MSV-040 (a) 要求「有快取與沒有快取 2 種情況，Disney+ 分區最上方都有這一列」。實際帳號的版面也是 Netflix 在前，所以會遇到。

## 其他觀察

- 焦點移到按鈕後，Netflix 第 1 列第 1 張卡片仍有白色外框，畫面上有 2 個焦點。log 仍印 `layout focus tile=48,…`。
- Disney+ 的重新登入畫面：方法 1 是 `omniplay login disney --from-browser`，方法 2 是「用密碼登入」，註明「目前可能失敗，是已知問題」。這和設計文件相同。REQ-MSV-041 寫「畫面沒有『密碼』2 個字」，方法順序歸 DEF-DSN-PASSWORD-LOGIN 處理。
- 重新登入畫面沒有開著時改變登入資料檔：log 印 `login file replaced service=disney`，沒有 `lifted`。

## 單元測試

- 指令：main `93940f2b` 的 `cargo test --release --locked --lib`，只跑本任務新增的 10 個測試。
- 結果：`10 passed; 0 failed`。
- 涵蓋範圍：
  - `any_request_not_logged_in_marks_the_section`：卡片（`card`）、列換新（`row`）、清單（`list`）。對應 (e)、(f)、(h)。
  - `page_not_logged_in_is_the_expired_bar`（選單頁）、`grid_set_not_logged_in_is_the_expired_bar`（Disney+ 的格狀頁）。對應 (g)。
  - `genre_not_logged_in_marks_the_section`：類型頁。
  - `expired_state_asks_for_nothing`：沒有計時器，不為了偵測送請求。對應 (j)。
  - `relogin_from_the_bar_clears_it`：從按鈕登入成功後，這一列消失。對應 (i)。
  - `keyboard_reaches_the_bar_button`、`expired_bar_in_the_layout`、`other_errors_do_not_expire`、`login_methods`。
- 視窗的假資料只能注入「啟動時就失效」，(e)～(h) 啟動後才失效的情況只用單元測試確認。
