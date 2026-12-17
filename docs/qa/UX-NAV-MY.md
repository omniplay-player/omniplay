# qa 報告：UX-NAV-MY

- **Issue：** #305
- **說明：** 合併時沒有 qa 報告。本檔從 v0.5.0-rc.1 的 rc 重測開始。

## v0.5.0-rc.1 重測

- **版本：** v0.5.0-rc.1（`0121c5a4`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `af6eb69ae0a11b30`）
- **判定：** PASS（不用帳號的範圍。驗收 4 帳號實測另記）
- **日期：** 2026-12-17 23:37～23:53
- **執行環境：** 每次執行用新的暫時 `HOME` 與 4 個 `XDG_*`。主 tree 的 `tools/headless.sh`。`browse --fake tests/fixtures/browse`（取自 `0121c5a4`）。`OMNIPLAY_NO_AUDIO=1`，`NFVIEW_UI_LAYOUT=1`。負載 load1 在 5.63～61.77 之間

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| 1. `Catalog::page(NavPage::My)` | PASS | 引用 rc 的 `cargo test`（`docs/releases/v0.5.0-rc.1.log`）：`catalog::tests::my_list_is_home_queue_row`、`my_list_without_queue_row_is_empty`、`my_list_fetches_home_when_not_cached`、`my_list_far_row_filled_once` 都是 ok |
| 轉送 | PASS | 引用 rc log：`commands::browse::tests::netflix_removed_no_connect_until_used`、`netflix_first_use_network_failure_retries` 都是 ok |
| 2. 點「我的清單」開頁 | PASS | platform 的腳本 `2:key=enter;4:tap=408,26;6:shot=…;7:click=0,0;9:shot=…;10:key=escape;11:shot=…;12:key=q`。`t=4.048 nav=my via=click`，`t=4.548 page=my ready ms=500 service=netflix rows=1`（假資料延遲 500 ms），`page=my ready ms=16 service=disney rows=1`。按鍵：`nav=my via=enter` → `ms=500`。「之後的版本提供」0 行 |
| 2. 頁面的片 | PASS | 截圖：Netflix「我的清單」排，計數 `#0 20/26`。假資料首頁 `queue` 排有 26 部 |
| 2. 點卡片開詳細頁 | PASS | `t=7.000 page=details open id=81082 kind=show`，502 ms ready。81082 是假資料首頁 `queue` 排的第 1 部 |
| 2. `Esc` 留在這一頁 | PASS | log `page=home back top=0`（和 main 的報告相同）。截圖：頂端列「我的清單」反白，畫面是 Netflix「我的清單」排與 Disney+「片單」排 |
| 3. test、clippy | PASS | 引用 rc log：lib `811 passed; 0 failed; 4 ignored`，`omniplay` 執行檔 24 passed |
| log | PASS | 結束碼都是 0。`panic` 0 行 |

- 帳號實測，qa 另做：驗收 4，用 Netflix 帳號確認這一頁的片和首頁「我的清單」排相同（不播放）。

## v0.5.0-rc.2

- **版本：** v0.5.0-rc.2（`a5726faa`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `06c2093d36dfa860`）
- **判定：** 引用 v0.5.0-rc.1 的結果（上一節）。
- **日期：** 2026-12-18
- **理由：** rc.1 到 rc.2 只多 1 個 commit `a5726faa`（DEF-NAVBAR-HIGHLIGHT）。它只改 `src/browse.rs`（1 行）與 `src/browse_home.rs`（詳細頁的導覽列反白）。本任務的驗收不含導覽列反白，所以沒有重跑。
- **rc.2 的 `cargo test`：** `docs/releases/v0.5.0-rc.2.log`，lib `812 passed; 0 failed; 4 ignored`，`omniplay` 執行檔 24 passed。
