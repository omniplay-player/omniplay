# qa 報告：UX-NAV-BAR

- **Issue：** #250
- **說明：** 合併時沒有 qa 報告。本檔從 v0.5.0-rc.1 的 rc 重測開始。

## v0.5.0-rc.1 重測

- **版本：** v0.5.0-rc.1（`0121c5a4`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `af6eb69ae0a11b30`）
- **判定：** PASS（不用帳號的範圍。驗收 4 不用假資料的頂端列，另記）
- **日期：** 2026-12-17 23:37～23:53
- **執行環境：** 每次執行用新的暫時 `HOME` 與 4 個 `XDG_*`。主 tree 的 `tools/headless.sh`。`browse --fake tests/fixtures/browse`（取自 `0121c5a4`）。`OMNIPLAY_NO_AUDIO=1`，`NFVIEW_UI_LAYOUT=1`。第 1 個按鍵 `2:key=enter` 選設定檔 #1。負載 load1 在 5.63～61.77 之間（本機有不屬於本專案的負載）

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| 1. 頂端列的項目，沒有服務名稱 | PASS | 截圖：首頁、節目、電影、最新熱門、我的清單、按照語言瀏覽、搜尋 /、設定檔 P。log `bar room=1248 shown=home,shows,movies,new,my,languages,search,profile menu=`。「我的頁面」已由 UX-NAV-BAR2 拿掉，和 main 相同 |
| 2. 點選各頁，2 秒內出現 | PASS | `t=4.057 nav=shows via=click` → `t=4.560 page=shows ready ms=502 service=netflix rows=3`（disney `ms=11 rows=1`）；`nav=movies` → `ms=501 rows=3`；`nav=new` → `ms=513 rows=2`；`nav=my` → `ms=514 rows=1`；`nav=languages` → `ms=502 rows=2`。假資料的 `delay_ms` 是 500 |
| 2. 只用按鍵切換 | PASS | 首頁第 1 排按上 2 次：`focus billboard=play`、`focus bar=home`。各頁再按上到 `focus bar=home`，按右 n 次與 `Enter`：`nav=shows via=enter`（503 ms）、`nav=movies via=enter`（502 ms）、`nav=new via=enter`（501 ms）、`nav=my via=enter`（500 ms）、`nav=languages via=enter`（502 ms） |
| 頁面開詳細頁再返回 | PASS | 語言頁 `key=down;key=enter`：`page=details open id=81112 kind=show`。`Esc` 後截圖仍是語言頁，焦點在韓語排第 1 張（`focus row=1 col=0`）。再按 `Esc`：`page=languages esc stay` |
| 回首頁 | PASS | `tap=52,26`：`nav=home via=click`、`page=home shown`、`page=home top` |
| 3. 拿掉 1 頁的假資料 | PASS | 複製假資料，刪除 `page-new.json`。log `bar room=1248 shown=home,shows,movies,my,languages,search,profile menu=`，沒有 `new`。`error`、`warn`、`panic` 0 行，結束碼 0 |
| 4. 不用假資料時的頂端列 | 未測 | 要用服務的 `Source`。BRIEF 不執行沒有 `--fake` 的 `browse`。帳號實測，qa 另做 |
| 5. 單元測試 | PASS | 引用 rc 的 `cargo test`（`docs/releases/v0.5.0-rc.1.log`）：`service::tests::default_page_methods_unsupported`、`browse_nav::tests::no_page_without_any_service`、`browse_nav::tests::page_sections_of_supporting_services_only`、`browse_nav::tests::page_file_removed_hides_item`、`browse_nav::tests::fake_pages_from_files` 都是 ok。lib `811 passed; 0 failed; 4 ignored` |
| 7. test、clippy、regress | PASS | 引用 rc log：lib 811 passed、`omniplay` 執行檔 24 passed，0 failed |
| log | PASS | 本任務的 5 次執行（nav、keys、keys2、t0、nonew）結束碼都是 0。`panic`、`error`、`warn` 0 行 |

- 異常（不影響判定）：在頂端列的頁面開詳細頁時，頂端列左邊多出「返回」，反白的項目往左錯 1 格。在節目頁開詳細頁，反白的是「首頁」。在語言頁開詳細頁，反白的是「我的清單」。在首頁開詳細頁，「首頁」沒有反白。本任務的驗收條件沒有這一項，交 qa 判斷是否登錄缺陷。

## v0.5.0-rc.2

- **版本：** v0.5.0-rc.2（`a5726faa`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `06c2093d36dfa860`）
- **判定：** PASS（導覽列的項目重跑。其他項目引用 v0.5.0-rc.1 的結果）
- **日期：** 2026-12-18 00:37
- **執行環境：** 每次執行用新的暫時 `HOME` 與 4 個 `XDG_*`。主 tree 的 `tools/headless.sh`。`OMNIPLAY_NO_AUDIO=1`，`NFVIEW_UI_LAYOUT=1`。假資料和 rc.1 相同（`tests/fixtures/browse` 取自 `0121c5a4`，和 `a5726faa` 相同）。負載 load1 是 11.12
- **方法：** 照 rc.1 的 log 還原每次執行的腳本（拿掉 `shot=`，最後加 `key=q`），用 rc.2 執行。比對 2 版 log 的事件：`nav=`、`page=`、`bar room=`、`menu=`、`focus bar=`。`ms=` 的值不比對。

| 執行 | 判定 | 證據 |
|---|---|---|
| nav（點選各頁、開詳細頁再返回、回首頁） | PASS | 事件 21 行，和 rc.1 相同。`bar room=1248 shown=home,shows,movies,new,my,languages,search,profile menu=`，`nav=shows via=click` 到 `nav=languages via=click`，`page=details open id=81112`，`page=languages esc stay`，`nav=home via=click` |
| keys（只用按鍵切換） | PASS | 事件 36 行，和 rc.1 相同 |
| keys2 | PASS | 事件 38 行，和 rc.1 相同 |
| t0 | PASS | 事件 3 行，和 rc.1 相同 |
| nonew（拿掉 `page-new.json`） | PASS | `bar room=1248 shown=home,shows,movies,my,languages,search,profile menu=`，沒有 `new`。和 rc.1 相同 |
| 詳細頁的反白 | PASS | 見 `docs/qa/DEF-NAVBAR-HIGHLIGHT.md` 的 rc.2 一節 |
| log | PASS | 5 次執行結束碼都是 0。`panic`、`error`、`warning` 0 行 |

### 帳號實測（2026-12-18，租約 NF-ACCT-1218）

- **執行檔：** `~/.local/bin/omniplay-rc`（v0.5.0-rc.2，sha256 開頭 `06c2093d36dfa860`）。
- **方式：** 17:38 與 17:47 各開 1 次 `browse`，都經 `tools/nflease.py run` 與主 tree 的 `tools/headless.sh`。設 `NFVIEW_UI_LAYOUT=1` 與 `OMNIPLAY_NO_AUDIO=1`。真實的設定，沒有 `--fake`。沒有按播放。
- **記錄：** 只用 log 判讀，沒有截圖。log 寫檔前過濾，過濾掉 0 行。
- **判定：** 驗收 4 PASS。

| 項目 | 判定 | 證據 |
|---|---|---|
| 4. 不用假資料時的頂端列 | PASS | `bar room=1248 shown=home,mylist,search,profile`（t=0.007，服務還沒有回應）→ `shown=home,my,search,profile`（t=0.562，Netflix 就緒）→ `shown=home,shows,movies,my,search,profile`（t=0.639，Disney+ 就緒）。2 次相同。真實服務不支援「最新熱門」與「按照語言瀏覽」，這 2 項不顯示（派工條件 3） |
| 點「我的清單」 | PASS | `tap=306,40`：`nav=my via=click`，`page=my open services=netflix,disney` |
| log | PASS | 結束碼 0。`panic` 0 行，`license` 0 行 |

## v0.5.0-rc.3

- **版本：** v0.5.0-rc.3（`d5867fa3`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `d65df4a29211b955`）
- **判定：** 引用上一節 v0.5.0-rc.2 的結果。
- **日期：** 2026-12-18
- **理由：** rc.2 到 rc.3 只多 1 個 commit `d5867fa3`（DEF-BACK-SHRINK）。它只改 `src/ui.rs`（視窗最大化時不拖動）與 `docs/usage.md`（1 行）。照 `handoff/RC-v0.5.0-pm.md` 第 12 節，沒有重跑。
- **rc.3 的 `cargo test`：** `docs/releases/v0.5.0-rc.3.log`，lib `813 passed; 0 failed; 4 ignored`，`omniplay` 執行檔 24 passed。
