# qa 報告：UX-NAV-BAR2

- **Issue：** #270
- **說明：** 合併時沒有 qa 報告。本檔從 v0.5.0-rc.1 的 rc 重測開始。

## v0.5.0-rc.1 重測

- **版本：** v0.5.0-rc.1（`0121c5a4`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `af6eb69ae0a11b30`）
- **判定：** PASS（不用帳號的範圍。真實服務的「我的清單」頁另記）
- **日期：** 2026-12-17 23:37～23:53
- **執行環境：** 每次執行用新的暫時 `HOME` 與 4 個 `XDG_*`。主 tree 的 `tools/headless.sh`。`browse --fake tests/fixtures/browse`（取自 `0121c5a4`）。`OMNIPLAY_NO_AUDIO=1`，`NFVIEW_UI_LAYOUT=1`。用 `size=` 改視窗寬度。負載 load1 在 5.63～61.77 之間

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| 1. 頂端列 8 項（寬 1280） | PASS | `bar room=1248 shown=home,shows,movies,new,my,languages,search,profile menu=`。截圖：首頁、節目、電影、最新熱門、我的清單、按照語言瀏覽、搜尋 /、設定檔 P。沒有「我的頁面」與「遊戲」 |
| 2. 「我的清單」開頁面 | PASS | `tap=408,26`：`nav=my via=click`，`page=my ready ms=15 service=disney rows=1`，`page=my ready ms=514 service=netflix rows=1`。截圖有 Netflix「我的清單」排與 Disney+「片單」排 |
| 3. 寬 700（收 2 項） | PASS | `size=700,720`：`bar room=668 shown=home,shows,movies,new,browse,search,profile menu=my,languages`。截圖沒有重疊或切掉 |
| 3. 最小寬度（收最多項） | PASS | `size=400,720`：`script: size width 400 below the least width, 496`，`bar room=464 shown=home,shows,browse,search,profile menu=movies,new,my,languages`。頂端列截圖沒有重疊或切掉 |
| 3. 從選單開每個收進去的項目（寬 496） | PASS | `menu=browse open items=movies,new,my,languages`。`nav=movies via=menu-enter` → `ms=502`；`nav=new via=menu-enter` → `ms=504`；`nav=my via=menu-enter` → `ms=501`；`nav=languages via=menu-enter` → `ms=500`。都在 2 秒內 |
| 4. 選單用滑鼠與按鍵操作 | PASS | 寬 700：`tap=404,26` → `nav=browse via=click`、`menu=browse open items=my,languages`；`key=down` → `focus menu=languages`；`key=enter` → `menu=browse close via=pick`、`nav=languages via=menu-enter`，500 ms ready |
| 4. 選單開著時按 `Esc` | PASS | `menu=browse close via=esc`，頁面不變。再按 `Esc`：`page=languages esc stay` |
| 5. 頁面上按 `Esc` 留在頁面 | PASS | `page=shows esc stay`、`page=languages esc stay` |
| 6. 項目名稱沒有服務名稱 | PASS | 3 種寬度的截圖與選單截圖（「我的清單」、「按照語言瀏覽」） |
| 7. 單元測試 | PASS | 引用 rc 的 `cargo test`（`docs/releases/v0.5.0-rc.1.log`）：`browse_nav::tests::eight_items_my_list_opens_my_page`、`browse_home::tests::bar_layout_browse_menu`、`browse_home::tests::bar_min_width_fits`、`browse_home::tests::browse_menu_keys`、`browse_nav::tests::escape_stays_on_page` 都是 ok。lib `811 passed; 0 failed` |
| log | PASS | 4 次執行（w700、w496、w496b、keys）結束碼都是 0。`panic`、`error`、`warn` 0 行 |

- 帳號實測，qa 另做：真實服務的「我的清單」頁。
- 寬 496 的截圖中，Netflix 分區的「移除這個服務（Del）」按鈕右端超出視窗。這是分區標題列，不是頂端列，不在本任務的驗收範圍。

## v0.5.0-rc.2

- **版本：** v0.5.0-rc.2（`a5726faa`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `06c2093d36dfa860`）
- **判定：** PASS（導覽列的項目重跑。其他項目引用 v0.5.0-rc.1 的結果）
- **日期：** 2026-12-18 00:37
- **執行環境：** 每次執行用新的暫時 `HOME` 與 4 個 `XDG_*`。主 tree 的 `tools/headless.sh`。`OMNIPLAY_NO_AUDIO=1`，`NFVIEW_UI_LAYOUT=1`。假資料和 rc.1 相同（`tests/fixtures/browse` 取自 `0121c5a4`，和 `a5726faa` 相同）。負載 load1 是 11.12
- **方法：** 照 rc.1 的 log 還原每次執行的腳本（拿掉 `shot=`，最後加 `key=q`），用 rc.2 執行。比對 2 版 log 的事件：`nav=`、`page=`、`bar room=`、`menu=`、`focus bar=`。`ms=` 的值不比對。

| 執行 | 判定 | 證據 |
|---|---|---|
| w700（寬 700，選單用滑鼠與按鍵） | PASS | 事件 20 行，和 rc.1 相同 |
| w496（最小寬度） | PASS | `bar room=464 shown=home,shows,browse,search,profile menu=movies,new,my,languages`。和 rc.1 相同 |
| w496b（從選單開每個收進去的項目） | PASS | 事件 32 行，和 rc.1 相同 |
| keys | PASS | 事件 36 行，和 rc.1 相同 |
| log | PASS | 4 次執行結束碼都是 0。`panic`、`error`、`warning` 0 行 |

### 帳號實測（2026-12-18，租約 NF-ACCT-1218）

- **執行檔：** `~/.local/bin/omniplay-rc`（v0.5.0-rc.2，sha256 開頭 `06c2093d36dfa860`）。
- **方式：** 17:38 與 17:47 各開 1 次 `browse`，都經 `tools/nflease.py run` 與主 tree 的 `tools/headless.sh`。設 `NFVIEW_UI_LAYOUT=1` 與 `OMNIPLAY_NO_AUDIO=1`。真實的設定，沒有 `--fake`。沒有按播放。
- **記錄：** 只用 log 判讀，沒有截圖。log 寫檔前過濾，過濾掉 0 行。
- **判定：** 真實服務的「我的清單」頁 PASS。

| 項目 | 判定 | 證據 |
|---|---|---|
| 開頁 | PASS | `nav=my via=click`，`page=my ready ms=525 service=netflix rows=1`，`page=my ready ms=705 service=disney rows=1` |
| 頁面的片 | PASS | 滑鼠停在 Netflix 排的第 1～5 張：`card open full row=0` 的 id 是 `70299043`、`81024821`、`81278456`、`81091393`、`70178217`。Disney+ 排展開 2 張（`row=1`） |
| log | PASS | 結束碼 0。`panic` 0 行，`license` 0 行 |

- 和首頁「我的清單」排的比對，見 `docs/qa/UX-NAV-MY.md`。

## v0.5.0-rc.3

- **版本：** v0.5.0-rc.3（`d5867fa3`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `d65df4a29211b955`）
- **判定：** 引用上一節 v0.5.0-rc.2 的結果。
- **日期：** 2026-12-18
- **理由：** rc.2 到 rc.3 只多 1 個 commit `d5867fa3`（DEF-BACK-SHRINK）。它只改 `src/ui.rs`（視窗最大化時不拖動）與 `docs/usage.md`（1 行）。照 `handoff/RC-v0.5.0-pm.md` 第 12 節，沒有重跑。
- **rc.3 的 `cargo test`：** `docs/releases/v0.5.0-rc.3.log`，lib `813 passed; 0 failed; 4 ignored`，`omniplay` 執行檔 24 passed。
