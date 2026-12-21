# qa 報告：DEF-NF-PINOT-GATE（Netflix 帳號實測）與 NF-OBS-NEXT 第 33 項

- **Issue：** #362（PR #363）
- **合併 commit：** `3d10356f`。執行檔：用 `git archive` 取出後 build，31273856 bytes，和 platform 的報告相同。sha256 開頭 `a40923b0a6cc99b0`。
- **日期：** 2026-12-18 20:17～20:19
- **租約：** `DEF-NF-PINOT-GATE`（lead 發，到 20:37）。`omniplay` 的指令都在同 1 次 `tools/nflease.py run` 內執行。omniplay 沒有播放。20:19 歸還。
- **網頁版：** lead 開的測試瀏覽器（CDP `127.0.0.1:9336`，無頭）。用 `Page.navigate` 開 `/browse` 2 次（20:17:48、20:18:54），讀完回到 `about:blank`。2 次都出現設定檔選擇畫面，沒有點。
- **同時播放：** 使用者在 `w1A:pBV` 播 Disney+（log 是 HLS 的分段）。Netflix 的項目照常做（停止條件只在使用者播 Netflix 時）。
- **記錄：** 只記結構。原始 HTML 沒有存檔，也沒有印到 pane。

## 結果

- 種類是 `cache outside reactContext`。快取在 HTML 中另 1 段指派，lead 的判斷 (A) 成立。
- `catalog home` 與 `browse` 的 log 相同：

```
[catalog] pinot start page: cache outside reactContext; reading /browse again
[catalog] pinot cache: ROOT_QUERY outside, pinotBrowsePage outside, script netflix.reactContext.models.graphql
[catalog] pinot failed: cache outside reactContext; using loco
```

| 指令 | 結果 |
|---|---|
| `omniplay catalog home 10 1` | 結束碼 0。`generation 1, 10 rows`。10 排的 `context` 依序是 `popularTitles`、`continueWatching`、`genre`、`genre`、`similars`、`similars`、`watchAgain`、`similars`、`genre`、`newThisWeek`（`loco` 的排） |
| `omniplay browse`（不播放） | 結束碼 0。`section=netflix ready rows=20`。「我的清單」頁 `service=netflix rows=1`。`quit via=Q` |
| license | omniplay 沒有播放。2 個 log 的 `license`、`E123`、`Quota`、`LEASE` 都是 0 行 |

- `browse` 也讀了 Disney+ 的首頁與「我的清單」（`services netflix,disney`），這是 `browse` 原本的行為，沒有播放。

## NF-OBS-NEXT 第 33 項：原始 HTML 中快取的位置

- 方式：CDP `Network.getResponseBody` 讀 `/browse` 文件的原始 HTML，在記憶體中只算結構。
- 字串值換成 `…`，數字換成 `#`。

| 項目 | 第 1 次（20:17:48） | 第 2 次（20:18:54） |
|---|---|---|
| HTML 長度 | 817696 | 823742 |
| `<script>` 的數目 | 11 | 11 |
| `netflix.reactContext =` 所在的 `<script>` | 第 4 個（從 0 算） | 第 4 個 |
| `ROOT_QUERY` 所在的 `<script>` | 第 5 個 | 第 5 個 |
| `ROOT_QUERY` 在整份 HTML 出現的次數 | — | 1 |
| `pinotBrowsePage` 在整份 HTML 出現的次數 | — | 1 |

- 第 1 次沒有算整份 HTML 的次數。lead 的回覆要求另記次數，所以 20:18:54 再開 1 次，只讀 HTML。

包含 `ROOT_QUERY` 的 `<script>`（第 5 個）：

| 項目 | 值 |
|---|---|
| 標籤 | `<script>`（沒有屬性） |
| 長度 | 419526 |
| 開頭 80 字元 | `netflix.reactContext.models.graphql = JSON.parse(…);` |
| 指派的名稱 | 只有 `netflix.reactContext.models.graphql` |
| `ROOT_QUERY` 的位置 | 第 263 個字元 |
| `pinotBrowsePage` 的位置 | 第 2012 個字元 |
| 字面的 `"graphql"` 或 `\x22graphql\x22` | 都沒有 |

`netflix.reactContext =` 的 `<script>`（第 4 個）：

| 項目 | 值 |
|---|---|
| 長度 | 334779 |
| 開頭 80 字元 | `window.netflix = window.netflix || {}; netflix.reactContext = {…:…,…:{},…:{…:{…:` |
| 有沒有 `ROOT_QUERY` | 沒有 |

## 結論

- Pinot 的快取在第 4 個 `<script>` 之後的另 1 個 `<script>` 中。寫法是 `netflix.reactContext.models.graphql = JSON.parse(…);`。
- 這段的值是 1 個 JSON 字串，`JSON.parse` 之後才是物件。
- omniplay 只解析 `netflix.reactContext = …;` 那一段，所以 `models/graphql/data` 不存在。
- 選擇畫面的 HTML 也是這個結構。所以修正時不需要選設定檔。
- omniplay 的診斷行（`script netflix.reactContext.models.graphql`）和網頁版的 HTML 一致。所以 omniplay 拿到的 HTML 也有這段，判斷 (B)「omniplay 的 HTML 沒有快取」不成立。

## 原始資料

- qa scratchpad 的 `nfa/web_html.mjs`、`pg/run.sh`、`pg/h.json`、`pg/h2.json`、`pg/o1.txt`、`pg/o1.err`、`pg/b.log`（本機，沒有 commit）。

## v0.6.0-rc.1 重測

- **版本：** v0.6.0-rc.1（`ac350aa67`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `cfbbd0cc7c7c384a`）
- **判定：** PASS（不用帳號的範圍，帳號實測另記）
- **日期：** 2026-12-21 10:31:31～10:31:39
- **執行環境：** 每次用新的暫時 `HOME` 與 4 個 `XDG_*`。加主 tree 的 `tools/headless.sh`，設 `OMNIPLAY_NO_AUDIO=1` 與 `NFVIEW_UI_LAYOUT=1`，每次加 `timeout 90`。指令是 `browse --fake tests/fixtures/browse`，假資料取自 `ac350aa67`。沒有送服務的請求。負載（1 分鐘平均）15.68。和 TD-NF-HOME-PINOT 共用同 1 次 `browse --fake`

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| (a) 快取在另 1 段指派 | PASS | 引用 rc 的 `cargo test`（`docs/releases/v0.6.0-rc.1.log`）：`catalog_pinot::tests::cache_outside_kind_and_diag`、`catalog::tests::pinot_start_error_reads_browse_again` 都是 ok |
| (b) 沒有 `ROOT_QUERY` | PASS | 同上：`cache_outside_kind_and_diag`、`cache_failure_kinds` 都是 ok |
| (c) 診斷行沒有值與 id | PASS | 同上：`catalog_pinot::tests::cache_diag_format` 是 ok |
| 第 2 步 1. 讀 `JSON.parse` 指派 | PASS | 同上：`split_cache_assignment`、`js_string_literals` 都是 ok |
| 第 2 步 2. 寫法不符 | PASS | 同上：`split_cache_other_forms` 是 ok |
| 第 2 步 3. 2 段都有 | PASS | 同上：`split_cache_both` 是 ok |
| 第 2 步 4. `msl::react_context` 不變 | PASS | 同上：`msl::tests` 8 個都是 ok（`event_request_fields`、`msl_reads_replaced_site`、`production_timeouts`、`site_parse_catalog_fields`、`site_parse_diag_without_values`、`site_parse_memberapi_object`、`site_parse_memberapi_object_without_hostname`、`http_post_read_timeout_names_request`） |
| `browse --fake`（platform 的腳本 `2:key=enter;4:key=down;5:key=right;6:key=down;8:key=q`） | PASS | 結束碼 0。`profile service=netflix switched #1`，`page=home ready ms=502 rows=11 min_items=5`，`billboard service=netflix id=81005`，焦點 `row=1 col=0` → `row=1 col=1` → `row=2 col=0`，`quit via=Q`。log 的 `pinot` 0 行（`--fake` 不經過 `Catalog`），`panic` 0 行。`rows=11` 和 main 上 DEF-NF-PINOT-FETCHMORE 合併時相同 |
| build、test | PASS | 引用 rc 的 `cargo test`（`docs/releases/v0.6.0-rc.1.log`）：lib `925 passed; 0 failed; 4 ignored`，`omniplay` 執行檔 `24 passed` |
| Netflix 帳號實測（`pinot cache:` 診斷行） | — | 帳號實測：見本節的「Netflix 帳號確認」。main 上的結果：種類 `cache outside reactContext`，第 2 步後 `read from models.graphql assignment` |

### Netflix 帳號確認（2026-12-21，租約 RC-v0.6.0-NF）

- **依據：** `handoff/RC-v0.6.0-pm.md` 第 3 節。lead 發的租約，10:30 歸還。
- **方式：** `tools/nflease.py run` 開 rc.1 的 `browse` 1 次（10:29:03～10:29:46）。加主 tree 的 `tools/headless.sh`，聲音送到它的無聲裝置。設 `NFVIEW_AUDIO_STATS=1` 與 `NFVIEW_UI_LAYOUT=1`。不截圖。
- **腳本：** t=8 滑鼠移到第 0 排第 1 張，t=9.5 點卡片的 ▶，t=22 按 `→`（跳轉 1 次），t=34 按 `Esc`。
- **使用者的程序：** 開始前看使用者 browse 的 log，在 Netflix 首頁，沒有播放。

| 項目 | 結果 | log |
|---|---|---|
| 首頁的 Pinot | PASS | `[catalog] pinot cache: read from models.graphql assignment`，`section=netflix ready title=Netflix rows=20`。`pinot failed` 0 行，`pinot errors` 0 行 |
| 卡片 ▶ 直接播放 | PASS | `card play id=81739044`、`play direct load ... kind=show`、`play pick season=1 episode=6 id=81739063 resume=true`、`play request ... direct=true`、`play start position ... start_s=2282 (bookmark)`、`loading hide reason=frame`。`page=details open` 0 行 |
| 預設音軌 | PASS | `[nfsource] audio default lang=ko index=0 native=yes`。stats `track=韓語 [原始]` |
| 跳轉 | PASS | `seek via=right target=2299.867 from=2289.867`，`seek lowres=on generation 2`，`seek first frame ... after 343 ms`，`seek lowres end generation 2: back to 1920x1080 ... 698.0 ms after the seek` |
| 結束與 license | PASS | t=34.462 `play end id=81739063 via=Esc license released ... release_ms=447`，`page=home back from play id=81739044 top=0`。`license request` 1 次。`E123`、`Quota`、`LEASE WARN` 0 行，`panic` 0 行，結束碼 0 |
| 主打區 | 未驗證 | `billboard service=netflix id=83143797`（可以播放的電影）。主打區是季或還沒上線的情況沒有遇到，`[catalog] billboard:` 0 行 |
