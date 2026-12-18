# qa 報告：UX-HOME

- **Issue：** #219
- **說明：** 合併時沒有 qa 報告。本檔從 v0.5.0-rc.1 的 rc 重測開始。

## v0.5.0-rc.1 重測

- **版本：** v0.5.0-rc.1（`0121c5a4`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `af6eb69ae0a11b30`）
- **判定：** PASS（不用帳號的範圍。真實帳號的主打區另記）
- **日期：** 2026-12-17 23:37～23:53
- **執行環境：** 每次執行用新的暫時 `HOME` 與 4 個 `XDG_*`。主 tree 的 `tools/headless.sh`。`browse --fake tests/fixtures/browse`（取自 `0121c5a4`）。`OMNIPLAY_NO_AUDIO=1`，`NFVIEW_UI_LAYOUT=1`。播放用 `play --fake` 的公開測試內容 Sintel。負載 load1 在 5.63～61.77 之間

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| REQ-UX-001 主打區 | PASS | `billboard service=netflix id=81005`（`page=home ready` 同一時間，t=3.003）。截圖：片名「Blue Letters 6」、簡介、「播放」、「更多資訊」 |
| REQ-UX-001「更多資訊」（只用按鍵） | PASS | `5:key=up;5.3:key=right;6:key=enter`：`focus billboard=play`、`focus billboard=info`、`billboard info id=81005`、`page=details open id=81005 kind=movie`，`ready ms=501` |
| REQ-UX-001「播放」（只用按鍵） | PASS | `key=up;key=enter`：`t=4.500 billboard play id=81005` → `t=6.150 playing id=81005 title=81005 start_ms=1148`（1.65 秒）。`Esc`：`play end id=81005 via=Esc license released`，回到詳細頁 |
| REQ-UX-001 沒有主打資料 | PASS | 複製假資料，刪除 `home-ux.json`：`billboard service=netflix none`，`page=home ready ms=503 rows=8`。按上：`focus bar=home`（沒有主打區那一步）。`error`、`warn`、`panic` 0 行 |
| REQ-UX-002 頂端列 | PASS | 見 UX-NAV-BAR、UX-NAV-BAR2 的重測。點「節目」、「最新熱門」、「首頁」：`nav=shows via=click`、`nav=new via=click`、`nav=home via=click`、`page=home top` |
| REQ-UX-003 排的箭頭 | PASS | `hover=640,500`，`tap=1266,517` 2 次，`tap=14,517`：`row=0 arrow=right left=5`、`row=0 arrow=right left=10`（同時 `row=0 request from=20`）、`row=0 arrow=left left=5`。截圖有左右 2 個箭頭 |
| REQ-UX-005 排名 | PASS | 最新熱門頁「本週熱門」排（`topTen`）截圖：前 6 張看得到的卡片左上角有 1～6，用介面的白字與深色底，沒有服務的排行標誌 |
| 2. 單元測試 | PASS | 引用 rc 的 `cargo test`（`docs/releases/v0.5.0-rc.1.log`）：`catalog::tests::home_billboard_rows`、`home_billboard_beyond_request`、`browse_home::tests::model_billboard_and_none`、`fake_billboard_and_ranked_row`、`rank_rule`、`arrow_pages`、`keys_bar_and_billboard`、`billboard_info_and_play` 都是 ok |
| 4. test、clippy | PASS | 引用 rc log：lib `811 passed; 0 failed; 4 ignored` |
| log | PASS | 5 次執行（home1、home2、nobb、rank、bbplay）結束碼都是 0。`panic`、`error` 0 行。bbplay 有 1 行 `[ui] warning: saved volume not used (no saved volume); default used`，原因是暫時的 HOME 沒有存過音量 |

- 和 main 報告的差異：main 報告的箭頭 log 是 `left=4`，rc 是 `left=5`、`left=10`。原因是之後合併的 UX-CARD 把每頁的卡片數改成 5（`layout home ... cols=5`），1 頁捲 5 張。行為符合 REQ-UX-003（1 頁是完整顯示的卡片數），不判 FAIL。
- 帳號實測，qa 另做：真實帳號的主打區。

## v0.5.0-rc.2

- **版本：** v0.5.0-rc.2（`a5726faa`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `06c2093d36dfa860`）
- **判定：** 引用 v0.5.0-rc.1 的結果（上一節）。
- **日期：** 2026-12-18
- **理由：** rc.1 到 rc.2 只多 1 個 commit `a5726faa`（DEF-NAVBAR-HIGHLIGHT）。它只改 `src/browse.rs`（1 行）與 `src/browse_home.rs`（詳細頁的導覽列反白）。本任務的驗收不含導覽列反白，所以沒有重跑。
- **rc.2 的 `cargo test`：** `docs/releases/v0.5.0-rc.2.log`，lib `812 passed; 0 failed; 4 ignored`，`omniplay` 執行檔 24 passed。

### 帳號實測（2026-12-18，租約 NF-ACCT-1218）

- **執行檔：** `~/.local/bin/omniplay-rc`（v0.5.0-rc.2，sha256 開頭 `06c2093d36dfa860`）。
- **方式：** 17:38 與 17:47 各開 1 次 `browse`，都經 `tools/nflease.py run` 與主 tree 的 `tools/headless.sh`。設 `NFVIEW_UI_LAYOUT=1` 與 `OMNIPLAY_NO_AUDIO=1`。真實的設定，沒有 `--fake`。沒有按播放。
- **記錄：** 只用 log 判讀，沒有截圖。log 寫檔前過濾，過濾掉 0 行。
- **判定：** 真實帳號的主打區 PASS。

| 項目 | 判定 | 證據 |
|---|---|---|
| 主打區 | PASS | 2 次 `browse` 都是 `billboard service=netflix id=83399892`，和 `page=home ready` 同一時間（t=1.521、1.537）。主打圖 `83399892_1920x1080` 讀取成功 |
| 沒有主打資料的服務 | PASS | `billboard service=disney none`，Disney+ 分區照常就緒（`section=disney ready rows=15`）。log 沒有錯誤 |
| 首頁 | PASS | `section=netflix ready rows=20`，`page=home ready ms=916 rows=20 min_items=10` |

## v0.5.0-rc.3

- **版本：** v0.5.0-rc.3（`d5867fa3`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `d65df4a29211b955`）
- **判定：** 引用上一節 v0.5.0-rc.2 的結果。
- **日期：** 2026-12-18
- **理由：** rc.2 到 rc.3 只多 1 個 commit `d5867fa3`（DEF-BACK-SHRINK）。它只改 `src/ui.rs`（視窗最大化時不拖動）與 `docs/usage.md`（1 行）。照 `handoff/RC-v0.5.0-pm.md` 第 12 節，沒有重跑。
- **rc.3 的 `cargo test`：** `docs/releases/v0.5.0-rc.3.log`，lib `813 passed; 0 failed; 4 ignored`，`omniplay` 執行檔 24 passed。
