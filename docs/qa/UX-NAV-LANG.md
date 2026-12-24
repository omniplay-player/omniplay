# qa 報告：UX-NAV-LANG

- **Issue：** #574（PR #578）
- **合併 commit：** `2188b27e`（0.20.0）。測試報告 `docs/test-reports/UX-NAV-LANG.md`。
- **執行檔：** main `1d9694bb`，用 `git archive` 取出後 build。
- **日期：** 2026-12-24
- **判定：** PASS（假資料）。REQ-UX-060 驗收 (5)，以及 (6)、(7) 在這一頁的部分都通過。沒有用 Netflix 帳號。

## 方式

- `browse --fake tests/fixtures/browse`，暫時的 HOME 與 XDG 目錄，Netflix 設定檔先選 #1。視窗用主 tree 的 `tools/headless.sh`。
- 按鈕與選單的座標取 `[ui] layout bar`、`[ui] layout lang` 的行。
- 截圖只在本機檢查，沒有放進 repo。

## 結果

| 驗收 | 步驟 | 結果 |
|---|---|---|
| 格狀清單、2 個選單 | 點頂端列的「按照語言瀏覽」 | PASS。0.5 秒後 49 張卡片，5 欄。頁首只有「原音」與「所有語言」2 個選單，沒有排序的選單 |
| 開頁的種類 | 截圖 | PASS。種類是「原音」 |
| 開頁的請求 | log | PASS。`[fake] languages page get items=49` 1 次，沒有 Falcor 請求 |
| 選單沒有請求 | 開語言選單、開種類選單 | PASS。開選單時沒有 `[fake] languages falcor` |
| 選單的文字 | 比對 `languages.json` 原音的 14 個語言 | PASS。選單 12 項：日語、韓語、法語、西班牙語、德語、義大利語、泰語、粵語、國語、印地語、土耳其語、葡萄牙語。`name` 是 null 的 2 項沒有出現 |
| 選第 2 個語言 | 點「韓語」 | PASS。`genre=90000101 from=0 to=48 items=18` 1 次，0.5 秒後卡片換成 18 張（假資料這個清單 18 項） |
| 種類選「字幕」 | 點種類選單的第 3 項 | PASS。`genre=81586478 from=0 to=48 items=49` 1 次，卡片換成 49 張 |
| 往下捲到底 | 按 `↓` 45 次 | PASS。載入 2 次：`from=49 to=96 items=48`（97 張）、`from=97 to=144 items=33`（130 張）。之後再按 `↓` 4.6 秒，沒有新的請求 |
| (6) 點卡片 | 點第 1 張 | PASS。31 ms 後 `page=details open id=81000` |
| (6) `Enter` | 第 2 張按 `Enter` | PASS。`page=details open id=81001` |
| (6) `Esc` | 詳細頁按 `Esc`，再按 1 次 | PASS。回到這一頁，第 2 次 `page=languages esc stay` |
| (7) 拿掉頁面的假資料 | 刪除 `page-languages.json` | PASS。頂端列沒有「按照語言瀏覽」，log 沒有錯誤 |

- 選「韓語」之後改種類為「字幕」，語言選單回到「所有語言」。種類各有自己的語言清單，所以合理。
- 每次載入的範圍是 48 項（`from=49 to=96`），在「49 張以內」的限制內。

## 單元測試

- 指令：`cargo test --release --locked --lib`，只跑本任務新增的測試。都通過（和 UX-NAV-NEW、UX-REMIND 的測試一起跑，`33 passed; 0 failed`）。
- 涵蓋：
  - Falcor 的路徑欄位和網頁版相同（`paths_are_the_web_ones`）。
  - 開頁 1 次 GET，每次選項 1 次 Falcor（`languages_page_reads_the_page_then_one_falcor_request_for_each_pick`）。
  - 舊的回應丟掉、失敗時保留卡片、拿掉頁面檔。

## 沒有做的項目

- 沒有用 Netflix 帳號開這一頁。Falcor 的路徑欄位和網頁版相同，只由單元測試確認。
