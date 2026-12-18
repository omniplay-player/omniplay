# qa 報告：UX-CARD 驗收 5（Netflix 帳號實測）

- **Issue：** #298（PR #300）
- **合併 commit：** `ffabd34`。執行檔：main `e0f5dc5` 的 release build，用 `git archive` 取出後 build，30948016 bytes（和 platform 報告的大小相同）。
- **日期：** 2026-12-17
- **方式：** Netflix 租約（lead 發）。`nflease.py run -- tools/headless.sh <執行檔> browse` 開 1 次，設 `NFVIEW_UI_LAYOUT=1` 與 `OMNIPLAY_NO_AUDIO=1`。按鍵腳本讓滑鼠在首頁各排的第 1～5 張卡片上各停 1.6 秒，再按 2 次下方向鍵，重複 4 輪，之後按 `q`。沒有按播放。
- **截圖：** 沒有截圖（lead 決定：畫面有服務的內容）。只用 log 判讀。

## 結果：PASS（季、集數、分鐘數的值沒有驗證）

| 項目 | 結果 |
|---|---|
| 「繼續觀看」排的批次讀取 | `page=home ready` 時 `card current request service=netflix why=row ids=18`，259 ms 後 `card current ready ... ids=18 found=18`。這 1 排（row 1）展開 5 張，沒有再送請求 |
| 其他排的影集卡片 | `why=card ids=1` 27 次，`ready ... found=1` 27 次，`card current failed` 0 行。每次 206～255 ms |
| 展開 | `card open full` 35 次：`progress=true episode=true` 30 次，`progress=true episode=false` 1 次（「繼續觀看」第 1 張，首頁資料有進度 11.1%），`progress=false episode=false` 4 次 |
| 停留時間 | `card open start` 的 `wait_ms` 是 400 或 401。到完全展開 700～717 ms |
| 收回 | `card close` 35 次，都是 `via=leave` |
| 測試影集 81697769 | row 5 第 1 張。`progress=true episode=true`，沒有再送請求（快取） |
| 首頁讀取次數 | 讀 1 次 `current` 的批次與 27 次單張，沒有重複讀同一部 |
| license | `license ok` 0 行，`license released` 0 行。log 沒有 `panic` |

- `current` 的真實回應可以解析：28 次請求都是 `found=` 等於 `ids=`，展開的影集卡片都有進度與集資訊。
- 季、集數與「已看/總長」的分鐘數只畫在畫面，log 沒有記值。測試影集的目前集（qa 之前播過第 8 集約 58 秒）沒有對照，記「沒有驗證」。
- `progress=false` 的 4 張，`current` 有回應（`found=1`），但沒有進度。這 4 張畫面上沒有進度條是否正確，log 讀不出來，記「沒有驗證」。

## 原始資料

- qa scratchpad 的 `card/nf.log`（只留 `[browse]`、`[ui]`、`[catalog]` 等行），本機，沒有 commit。
- Netflix 租約在 18:14 歸還。

## v0.5.0-rc.1 重測

- **版本：** v0.5.0-rc.1（`0121c5a4`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `af6eb69ae0a11b30`）
- **判定：** PASS（不用帳號的範圍。驗收 5 帳號實測另記）
- **日期：** 2026-12-17 23:37～23:53
- **執行環境：** 每次執行用新的暫時 `HOME` 與 4 個 `XDG_*`。主 tree 的 `tools/headless.sh`。`browse --fake tests/fixtures/browse`（取自 `0121c5a4`）。`OMNIPLAY_NO_AUDIO=1`，`NFVIEW_UI_LAYOUT=1`（b7 不設）。播放用 `play --fake` 的公開測試內容 Sintel。負載 load1 在 5.63～61.77 之間

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| a1 版面（REQ-UX-063、066） | PASS | `layout home tile=224.2x126.1 ratio=1.778 cols=5 peek=0.30`。截圖每排右上有計數，例如 `#0 20/26`、`#1 20/90` |
| b7 沒有排數量、卡片播放鈕 | PASS | 不設 `NFVIEW_UI_LAYOUT`：`layout` 0 行，截圖沒有排數量。滑鼠停在第 1 張，點播放鈕：`card close ... via=click`、`t=6.538 card play id=81034` → `t=8.673 playing id=95034003 title=81034 start_ms=1132`（2.1 秒）。`play start position id=95034003 start_s=600 (bookmark)` |
| b1 展開卡片與游標（REQ-UX-004、065） | PASS | 停在「繼續觀看」第 2 張：`cursor pointer`，`card open start row=0 col=1 id=81145 wait_ms=400`，`card open full ... ms=716 progress=true`，移開 `cursor default`、`card close ... via=leave`（移開後 9 ms）。第 1 張：`card=0,411,336,309`，在畫面左緣內 |
| b3 鍵盤焦點 | PASS | 滑鼠停在頂端列空白處，右 5 次、下 8 次：`card open` 0 行 |
| b4 影集卡片（REQ-UX-006） | PASS | 「卡片測試」排 89303：第 1 次 `card current request service=netflix why=card ids=1`，`ready ... found=1`。第 2 次展開 `progress=true episode=true`，沒有再送請求。截圖「第 1 季第 3 集：卡片測試 1-3」與「27 分鐘/64 分鐘」。電影 89301 `progress=true`，截圖「30 分鐘/90 分鐘」（假資料 1800/5400 秒）。89304 `progress=false`，截圖沒有進度條 |
| b6 「繼續觀看」第 2 頁 | PASS | 右 24 次：`row=0 more from=20 count=6 total=26`，`card current request ... why=row ids=2`，`ready ... found=1`。停在 89302：`card open full row=0 col=24 id=89302 ms=700 progress=true episode=true`，沒有再送請求。點卡片：`page=details open id=89302 kind=show`，`play pick season=2 episode=4 id=89302204 resume=true` |
| b8 `current` 失敗 | PASS | 複製假資料，`config.json` 的 `fail` 設 `{"op": "current", "from_s": 0, "to_s": 600}`：`card current failed service=netflix ids=2 (catalog: network error (3 retries failed))` 與 `ids=1`。log 沒有片名。卡片照樣展開：`card open full ... id=89302 ms=716 progress=false episode=false`、`... id=89303 ms=716 progress=false episode=false` |
| b10 其他畫面的游標（REQ-UX-065 (3)(4)） | PASS | 詳細頁：播放鍵、關閉鍵、第 1 集都是 `cursor pointer`，簡介文字是 `cursor default`，交替 3 次。設定檔畫面：設定檔按鈕 `pointer`，標題 `default`，交替 2 次 |
| REQ-UX-065 (1)(2)(5) | PASS | 卡片、右箭頭、頂端列「我的清單」都是 `cursor pointer`，之後移到排之間的空白處是 `cursor default`。展開卡片的播放鈕：最後 1 行仍是 `pointer`。同一張卡片停 2 秒：`pointer` 只有 1 行 |
| 2. 單元測試 | PASS | 引用 rc 的 `cargo test`（`docs/releases/v0.5.0-rc.1.log`）：`catalog::tests::current_batch`、`current_missing_fields`、`netdelay::tests::current_passes_through`、`browse::tests::card_current_cw_one_request_per_page`、`card_current_open_once_and_home_clears`、`card_current_failure_and_stale`、`browse_home::tests::card_rects_in_area`、`card_texts`、`card_tab_order` 都是 ok |
| 3. test、clippy | PASS | 引用 rc log：lib `811 passed; 0 failed; 4 ignored` |
| 4. 截圖 | PASS | 卡片與按鈕只有中性灰色與幾何圖形，沒有服務的標誌與品牌配色，沒有角標 |
| log | PASS | 10 次執行結束碼都是 0。`panic` 0 行。`error` 只有 b8 注入失敗的那 1 行。b7 有 1 行 `[ui] warning: saved volume not used (no saved volume); default used`，原因是暫時的 HOME 沒有存過音量 |

- 帳號實測，qa 另做：驗收 5，Netflix `current` 的真實值（季、集數、分鐘數）。main 的 qa 報告也記這些值「沒有驗證」。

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
- **判定：** PASS（季、集數、分鐘數的值仍然沒有驗證）。

| 項目 | 判定 | 證據 |
|---|---|---|
| 「繼續觀看」排的批次讀取 | PASS | `card current request service=netflix why=row ids=18`，`ready ... ids=18 found=18` |
| 第 1 排的卡片 | PASS | 滑鼠停在第 1 排的第 1～5 張。`why=card ids=1` 5 次，`ready ... found=1` 5 次，`card current failed` 0 行 |
| 展開 | PASS | `card open full` 5 次，700～701 ms。`progress=true episode=true` 4 次（`81739044`、`81749761`、`82065691`、`82024804`），`progress=false episode=false` 1 次（`81987919`） |
| 收回 | PASS | `card close` 5 次 |
| log | PASS | 結束碼 0。`panic` 0 行，`license` 0 行 |

- 季、集數與分鐘數只畫在畫面上，log 沒有記值。帳號實測不截圖，所以和上一次一樣，記「沒有驗證」。
- 下鍵捲到其他排之後，滑鼠位置沒有對到卡片，其他排沒有展開。

## v0.5.0-rc.3

- **版本：** v0.5.0-rc.3（`d5867fa3`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `d65df4a29211b955`）
- **判定：** 引用上一節 v0.5.0-rc.2 的結果。
- **日期：** 2026-12-18
- **理由：** rc.2 到 rc.3 只多 1 個 commit `d5867fa3`（DEF-BACK-SHRINK）。它只改 `src/ui.rs`（視窗最大化時不拖動）與 `docs/usage.md`（1 行）。照 `handoff/RC-v0.5.0-pm.md` 第 12 節，沒有重跑。
- **rc.3 的 `cargo test`：** `docs/releases/v0.5.0-rc.3.log`，lib `813 passed; 0 failed; 4 ignored`，`omniplay` 執行檔 24 passed。
