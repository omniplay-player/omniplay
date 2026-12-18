# qa 報告：UX-DETAILS

- **Issue：** #224
- **說明：** 合併時沒有 qa 報告。本檔從 v0.5.0-rc.1 的 rc 重測開始。

## v0.5.0-rc.1 重測

- **版本：** v0.5.0-rc.1（`0121c5a4`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `af6eb69ae0a11b30`）
- **判定：** PASS（不用帳號的範圍。Disney+ 集的簡介另記）
- **日期：** 2026-12-17 23:37～23:53
- **執行環境：** 每次執行用新的暫時 `HOME` 與 4 個 `XDG_*`。主 tree 的 `tools/headless.sh`。`browse --fake tests/fixtures/browse`（取自 `0121c5a4`）。`OMNIPLAY_NO_AUDIO=1`，`NFVIEW_UI_LAYOUT=1`。播放用 `play --fake` 的公開測試內容 Sintel。負載 load1 在 5.63～61.77 之間

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| REQ-UX-010 開詳細頁、關閉、再開（只用按鍵） | PASS | 下 5 次、右 2 次（`focus row=5 col=2`），`Enter`：`page=details open id=81124 kind=show`，`page=episodes ready ms=502 season=1 count=11`，`play pick season=1 episode=1 id=95124000 resume=false`。`Esc`：`page=home back top=2`、`focus row=5 col=2`。再開：同一部片 |
| REQ-UX-010 播放後返回 | PASS | 詳細頁按 `Enter`：`t=13.304 playing id=95124000 title=81124`。`Esc`：`play end id=95124000 via=Esc license released`、`page=details back from play id=81124`。再按 `Esc`：`page=home back top=2`、`focus row=5 col=2`，焦點與捲動位置不變 |
| REQ-UX-011 播放鍵的文字 | PASS | 搜尋「詳細頁」（`key=slash;text=詳細頁`）。截圖：「詳細頁測試電影 沒有進度」是「播放」，「詳細頁測試電影 有進度」是「繼續播放」，「詳細頁測試影集 看到第 3 集」是「繼續播放 第 1 季第 3 集」。log `play pick season=1 episode=3 id=89203103 resume=true` |
| REQ-UX-013 選集與季選單 | PASS | 89203：`seasons count=2`，`page=episodes ready ms=502 season=1 count=5`。截圖每集有縮圖、集數、集名、長度、簡介，第 3 集有進度條。`tap=1000,369` 開下拉選單（截圖有「第 1 季」、「第 2 季」），`tap=947,424`：`season index=1 number=2`，`page=episodes ready ms=500 season=2 count=4` |
| REQ-UX-013 只有 1 季 | PASS | 「詳細頁測試影集 只有 1 季」：`play pick season=1 episode=1 id=89204101 resume=false`，播放鍵「播放 第 1 季第 1 集」 |
| 從頂端列的頁面開詳細頁 | PASS | 語言頁 `key=down;key=enter`：`page=details open id=81112 kind=show`。`Esc` 後截圖仍是語言頁 |
| 2. 單元測試 | PASS | 引用 rc 的 `cargo test`（`docs/releases/v0.5.0-rc.1.log`）：`browse_details::tests::labels`、`pick_rule`、`disney_no_progress`、`season_menu_and_episodes`、`close_keeps_page_under`、`browse::tests::details_back_keeps_focus_and_seasons_switch` 都是 ok |
| 5. test、clippy | PASS | 引用 rc log：lib `811 passed; 0 failed; 4 ignored` |
| log | PASS | 5 次執行（det1、det2、det3、det5、detshows）結束碼都是 0。`panic`、`error` 0 行。det2 有 1 行 `[ui] warning: saved volume not used (no saved volume); default used`，原因是暫時的 HOME 沒有存過音量 |

- main 報告寫「第 5 排第 3 張」。實際是排的編號 5（第 6 排）第 3 張，id 81124。從第 1 排往下 4 次是 `row=4 col=2`，id 81135（電影）。
- 異常（不影響判定）：在頂端列的頁面開詳細頁時，反白的項目往左錯 1 格。節目頁反白「首頁」，語言頁反白「我的清單」。見 UX-NAV-BAR 重測的異常。
- 帳號實測，qa 另做：Disney+ 集的簡介（`visuals.description`）。

## v0.5.0-rc.2

- **版本：** v0.5.0-rc.2（`a5726faa`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `06c2093d36dfa860`）
- **判定：** 引用 v0.5.0-rc.1 的結果（上一節）。
- **日期：** 2026-12-18
- **理由：** rc.1 到 rc.2 只多 1 個 commit `a5726faa`（DEF-NAVBAR-HIGHLIGHT）。它只改 `src/browse.rs`（1 行）與 `src/browse_home.rs`（詳細頁的導覽列反白）。本任務的驗收不含導覽列反白，所以沒有重跑。
- **rc.2 的 `cargo test`：** `docs/releases/v0.5.0-rc.2.log`，lib `812 passed; 0 failed; 4 ignored`，`omniplay` 執行檔 24 passed。

## v0.5.0-rc.3

- **版本：** v0.5.0-rc.3（`d5867fa3`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `d65df4a29211b955`）
- **判定：** 引用上一節 v0.5.0-rc.2 的結果。
- **日期：** 2026-12-18
- **理由：** rc.2 到 rc.3 只多 1 個 commit `d5867fa3`（DEF-BACK-SHRINK）。它只改 `src/ui.rs`（視窗最大化時不拖動）與 `docs/usage.md`（1 行）。照 `handoff/RC-v0.5.0-pm.md` 第 12 節，沒有重跑。
- **rc.3 的 `cargo test`：** `docs/releases/v0.5.0-rc.3.log`，lib `813 passed; 0 failed; 4 ignored`，`omniplay` 執行檔 24 passed。
- **Disney+ 帳號實測：** 照第 12 節用 rc.3 的執行檔做。等 lead 發 Disney+ 租約，結果加在本節下方。
