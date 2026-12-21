# qa 報告：UX-NAV-DSN

- **Issue：** #259
- **說明：** 合併時沒有 qa 報告。本檔從 v0.5.0-rc.1 的 rc 重測開始。

## v0.5.0-rc.1 重測

- **版本：** v0.5.0-rc.1（`0121c5a4`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `af6eb69ae0a11b30`）
- **判定：** PASS（不用帳號的範圍。Disney+ 真實帳號的 3 頁另記）
- **日期：** 2026-12-17 23:37～23:53
- **執行環境：** 每次執行用新的暫時 `HOME` 與 4 個 `XDG_*`。主 tree 的 `tools/headless.sh`。`browse --fake tests/fixtures/browse`（取自 `0121c5a4`，含 Disney+ 假資料 `disney-page-*.json`）。`OMNIPLAY_NO_AUDIO=1`，`NFVIEW_UI_LAYOUT=1`。負載 load1 在 5.63～61.77 之間

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| 1. 3 頁的請求網址、解析、`pages()` 不送請求、其他 kind 不支援、`home` 網址不變 | PASS | 引用 rc 的 `cargo test`（`docs/releases/v0.5.0-rc.1.log`）：`disney_catalog::tests::page_urls_rows_and_titles`、`pages_sends_no_request`、`other_pages_unsupported`、`page_errors`、`home_rows_names_ranks_ids`、`commands::browse::tests::disney_lazy_pages_make_no_catalog` 都是 ok |
| 2. 頁面的排換頁（lead 同意改成這個測試） | PASS | 引用 rc log：`disney_catalog::tests::page_row_pages_with_its_set_only ... ok` |
| 3. 設定檔切換中取得的頁面不寫快取 | PASS | 引用 rc log：`disney_catalog::tests::page_across_switch_writes_no_cache ... ok`、`home_across_switch_writes_no_cache ... ok` |
| 4. test、clippy | PASS | 引用 rc log：lib `811 passed; 0 failed; 4 ignored`，`omniplay` 執行檔 24 passed |
| Disney+ 假資料的頁面（畫面） | PASS | 點頂端列：`page=shows ready ms=11 service=disney rows=1`、`page=movies ready ms=14 service=disney rows=1`、`page=my ready ms=15 service=disney rows=1`。最新熱門與語言頁 `open services=netflix`，沒有 Disney+ 分區。「我的清單」截圖有 Disney+ 分區「片單」3 張卡片 |
| 快取 log 的 `page=` | PASS | `[catalog_cache] service=disney page=home wrote titles=17`、`[catalog_cache] service=netflix page=home wrote titles=175`。netflix 的片數是 175，main 合併時是 170，差的 5 部是之後 UX-CARD 加的「卡片測試」排（`home-ux.json`） |
| 5. 開視窗加 `tools/headless.sh` | PASS | 所有執行都經主 tree 的 `tools/headless.sh`。結束碼 0，`panic`、`error`、`warn` 0 行 |

- 帳號實測，qa 另做：Disney+ 真實帳號的節目、電影、片單頁（`--fake` 的假 `Source` 不經 `DisneyCatalog`）。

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
- **Disney+ 帳號實測：** 見下面。

### Disney+ 帳號實測（2026-12-21）

- **判定：** PASS。真實帳號的節目、電影、我的清單 3 頁都有 Disney+ 分區的排。
- **租約：** RC-v0.5.0-DSN（第 2 次，lead 發，10:05～12:35）。10:21 歸還。
- **執行檔：** `~/.local/bin/omniplay-rc`（v0.5.0-rc.3，sha256 開頭 `d65df4a29211b955`）。
- **方式：** 用 `tools/nflease.py run --service disney` 開 `browse` 3 次（10:07、10:13、10:19，每次之間等 300 秒）。指令加主 tree 的 `tools/headless.sh`，聲音送到它的無聲裝置。設 `NFVIEW_UI_LAYOUT=1`。帳號畫面不截圖。
- **使用者的程序：** 每次開始前看使用者 browse 的 log 最後幾行。3 次都在 Netflix 首頁，沒有播 Disney+。沒有結束使用者的程序。

| 次 | 操作 | log | 結果 |
|---|---|---|---|
| 1 | 點頂端列「節目」 | `page=shows open services=disney`，`[catalog_cache] service=disney page=shows wrote titles=220`，`page=shows ready ms=763 service=disney rows=11` | PASS |
| 1 | 點「電影」 | `page=movies open services=disney`，`wrote titles=340`，`page=movies ready ms=784 service=disney rows=17` | PASS |
| 2 | 點「我的清單」 | `page=my open services=netflix,disney`，`page=my ready ms=300 service=netflix rows=1`，`[catalog_cache] service=disney page=my wrote titles=2`，`page=my ready ms=554 service=disney rows=1` | PASS |

- 2 次都沒有播放，`license` 0 行，`panic` 0 行，結束碼都是 0。
- 首頁：`[catalog_cache] service=disney page=home wrote titles=265`（第 1 次），`page=home ready ... rows=15`。
- 第 1 次點「我的清單」的座標（407,40）落在「搜尋」（`page=search open`）。真實帳號的頂端列是 `shown=home,shows,movies,my,search,profile`，沒有「最新熱門」與「按照語言瀏覽」，「我的清單」在左邊 1 格。第 2 次改點 300,40。頂端列的項目數照服務而不同，是規格內的動作。
