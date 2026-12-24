# qa 報告：UX-NAV-NEW

- **Issue：** #562（PR #563）
- **合併 commit：** `efd37421`（0.20.0）。測試報告 `docs/test-reports/UX-NAV-NEW.md`。
- **執行檔：** main `1d9694bb`，用 `git archive` 取出後 build。
- **日期：** 2026-12-24
- **判定：** PASS（假資料）。REQ-UX-060 驗收 (4)、(6)、(7) 都通過。沒有用 Netflix 帳號。

## 方式

- `browse --fake tests/fixtures/browse`，暫時的 HOME 與 XDG 目錄，Netflix 設定檔先選 #1。視窗用主 tree 的 `tools/headless.sh`。
- 截圖只在本機檢查，沒有放進 repo。

## 結果

| 驗收 | 步驟 | 結果 |
|---|---|---|
| (4) 沒有主打區 | 點頂端列的「最新熱門」 | PASS。頁首是「最新熱門」，下面直接是排，沒有主打區 |
| (4) 排和假資料相同 | 比對 `latest.json` | PASS。6 排：本週新上架 30、本週熱門 10、即將上線 20、大家都在看 20、下週開播 14、搶先預告 12。畫面的排名與數量相同 |
| (4) 開頁的請求 | log | PASS。`[fake] latest page get rows=4` 1 次，前 4 排沒有 Falcor 請求 |
| (4) 第 5 排起 | 按 `↓` 到第 5 排 | PASS。`page=new more`，`[fake] latest locos path from=4 to=50 rows=2` 1 次，之後 `total=6` |
| (4) 沒有 `CLCSInterstitialLolomo` | `rg -c CLCS` | PASS。0 筆 |
| (6) 點卡片 | 點第 1 排第 1 張 | PASS。36 ms 後 `page=details open id=81120` |
| (6) `Enter` | 第 6 排第 1 張按 `Enter` | PASS。`page=details open id=81100` |
| (6) `Esc` | 詳細頁按 `Esc`，再按 1 次 | PASS。回到最新熱門頁，第 2 次 `page=new esc stay` |
| (7) 拿掉頁面的假資料 | 刪除 `page-new.json` | PASS。頂端列沒有「最新熱門」，log 沒有錯誤 |
| 不能退步 | 開節目、電影、首頁 | PASS。各頁 `ready`，節目與電影頁有 Netflix 的排與 Disney+ 的格狀頁 |

- 只刪除 `latest.json`、保留 `page-new.json` 時，頂端列仍有「最新熱門」。頁面是否顯示，由頁面的假資料決定。

## 單元測試

- 指令：`cargo test --release --locked --lib`，只跑本任務新增的 9 個測試。都通過（和 UX-NAV-LANG、UX-REMIND 的測試一起跑，`33 passed; 0 failed`）。
- 涵蓋：從頁面取 loco id 與前 4 排（`page_gives_loco_id_and_first_4_rows`）、第 5 排起的 `path` 和網頁版相同（`more_paths_are_the_web_ones`、`more_rows_are_ranks_4_and_up`）、開頁只有 1 次頁面請求（`latest_page_reads_the_page_then_one_falcor_request`）。

## 沒有做的項目

- 沒有用 Netflix 帳號開這一頁。Falcor 的 `path` 和網頁版相同，只由單元測試確認。
