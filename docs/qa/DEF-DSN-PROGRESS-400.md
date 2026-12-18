# qa 報告：DEF-DSN-PROGRESS-400（帳號驗收 5、6）

- **Issue／PR：** issue #277，PR #279（合併 commit `f88be48`）
- **版本：** platform 合併時 build 的執行檔（`../wt/platform-merge`，HEAD `643482a`，`src`、`Cargo.toml`、`Cargo.lock` 和 `f88be48` 相同），複製到 qa 的 scratchpad。sha256 開頭 `c2a9736e932bdb95`，30766800 bytes。qa 自己的 build 要 40 分鐘以上，租約內來不及，所以停止。
- **日期：** 2026-12-17 04:20～04:44
- **租約：** Disney+ 主租約 `DEF-DSN-PROGRESS-400`（04:20:25 發，04:44 歸還）。
- **其他程序：** 使用者的 `omniplay-dev browse`（PID 44082，`6825803`）執行中。照決定 107 第 6 項記錄，沒有停止它。
- **判定：** 驗收 5 PASS。驗收 6 **[不確定]**（見下方）。

## 驗收 5：進度回報不再回 HTTP 400

- 片子：DEF-DSN-MULTIMAP 那一集（`<title>`）。指令 `play https://www.disneyplus.com/play/<id>`，`NFVIEW_DSN_PROGRESS_VALIDATE=1`，`NFVIEW_UI_SCRIPT='300:key=q'`。經 `tools/nflease.py run --service disney` 與主 tree 的 `tools/headless.sh`。
- 04:27:11 開始，04:32:14 結束，結束碼 0。

| 項目 | 結果 |
|---|---|
| `playbackStarted` | `[disney] progress playbackStarted sent` |
| `playbackHeartbeat` | `sent` 9 次 |
| `playbackEnded` | `sent`（`license released` 之後），`waited 308 ms for the last events` |
| `progress: HTTP 400` | 0 行（v0.4.0-rc.1 是每個事件都 400） |
| validate | `[disney] progress validate: HTTP 403, errors 1: not-entitled@-` |
| 播放 | 從 0 秒開始。`frames: shown=7154 dropped=0`，`span=298.87s`，`avg_fps=23.93`。第 300 秒按 `Q`，`license released`，`release_ms=8` |
| log | `Bearer`、`eyJ`、`hmac=`、`psid=`、`aid=`、`did=`：0 行 |

- validate 端點回 403 `not-entitled`，錯誤的欄位路徑是 `-`（沒有欄位）。這個用戶端沒有用 validate 端點的權限 **[不確定]**。實際的進度回報都是 `sent`。交 lead 轉 triage。
- 第 1 次指令用了裸 id（`play 6a72054a-…`），omniplay 把它當成頁面 id：`getPage: HTTP 404, error code explore-not-supported`，04:22:03 結束。沒有 license 請求。改用 `/play/` 網址後正常。

## 驗收 6：網頁版的「繼續收看」

- 播放前（04:21:55）：9335 的首頁有「繼續收看」排，6 個連結（3 部片，每部 2 個連結）。這部片不在排中，目錄 API 的回應也沒有這部片的 id。
- 停止後 10 分鐘（04:42:48）：同樣 6 個連結、3 部片，沒有這部片。3 張卡片的剩餘時間和播放前的片相同（qa 只在 scratchpad 記片名）。
- **問題：** 9335 的網頁版顯示「您的內容分級設定為 PG」，「繼續收看」的 3 部片都是普遍級的片。omniplay 用的是設定檔 #2（`remembered #2`）。網頁版和 omniplay 可能不是同一個設定檔 **[不確定]**。不切換設定檔，所以沒有改用網頁版確認。
- **omniplay 端的確認（04:43:49，`browse`，不播放）：** 設定檔 #2 的 Disney+「繼續收看」排（第 21 排，43 個）。前 5 個的 id 和 01:45（v0.4.0-rc.1，DSN-ACCT-1 的 e）完全相同，第 1 個仍是 e 播的影集。剛播的這部片沒有出現在前 5 個。前 5 個的 `pct` 都是 `-`。
- 判讀：
  - 進度如果有儲存，剛播的片可能排在第 1 個。結果沒有，所以可能沒有儲存 **[不確定]**。
  - 「繼續收看」的排序是否依最近觀看、更新要多久，qa 都不確定。
- 結論：驗收 6 **[不確定]**。要確認時，需要 lead 讓網頁版用設定檔 #2，或由 triage 指定別的確認方法。

## 沒有驗證的項目

- 驗收 6 的位置差（小於 60 秒）：沒有找到這部片的進度，沒有比較。
- 驗收 1～4（單元測試）、clippy、regress：以 platform 的結果為準（`docs/test-reports/DEF-DSN-PROGRESS-400.md`）。

## 原始資料

- qa scratchpad 的 `prog400/play.log`、`prog400/b.log`、`prog400/cw-before.json`、`prog400/cw-after.json`、`acct/web_cwpos.mjs`、`acct/web_cwrow.mjs`（本機，沒有 commit）。截圖寫完報告後刪除。

## 追加：triage 6.5 節第 1、2 項（2026-12-17，只讀 qa 的原始資料）

不用帳號，不送請求。只讀 qa scratchpad 的 `prog400/play.log`、`prog400/b.log`、`prog400/cw-after.json`、`prog400/cwrow.json`。

### 第 1 項：`subject without sessionId`／`profileId`

- `play.log` 中 `subject without` 是 0 行（`sessionId` 0 行，`profileId` 0 行）。
- `f88be48` 的 `src/disney_play.rs` 747、750 行在缺少時一定印這 2 行。所以這次播放的 `subject` 有 `sessionId` 與 `profileId`。
- 同一個 log 的 `progress` 行：`playbackStarted sent` 1 次，`playbackHeartbeat sent` 9 次，`playbackEnded sent` 1 次，validate 403 1 次。

### 第 2 項：設定檔 #2 的「繼續收看」排有沒有這部片

- **結果：** 原始資料只有前 5 個的 id，前 5 個沒有這部片。第 6～43 個沒有記錄，**不能判定**。
- `b.log` 只對每個服務的「繼續收看」排印前 5 個（`progress row=21 col=0`～`col=4`）。43 是截圖上的數量，截圖已刪除。
- `b.log` 的 id 是 `entity-<uuid>`。播放用的 id 是 `/play/` 網址的 id（`play.log` 寫 `(deeplink)`）。2 種 id 不同。`entity-` 後面的 uuid 和播放的 id 也不同。qa 的原始資料沒有這部片的 `entity-` id **[不確定]**。所以前 5 個「沒有」的判定，只依 uuid 不同。
- `cw-after.json`：網頁版的排，用 `/play/<id>` 比對，`target_index` 是 -1（6 個連結，3 部片）。網頁版可能不是設定檔 #2（見驗收 6）。
- `cwrow.json`：網頁版的排，3 張卡片的剩餘時間和播放前相同。

### 要確認時

- 用 `browse` 記錄設定檔 #2「繼續收看」排全部 43 個的 id，同時取得這部片的 `entity-` id。這要用帳號。照 6.5 節的修正後實測做，或由 lead 另行決定。

## Redo：帳號驗收 6、7（2026-12-17，`26fdcac`）

- **Issue／PR：** issue #277，PR #287（合併 commit `26fdcac`）。
- **版本：** platform 合併時 build 的執行檔（`src`、`Cargo.toml`、`Cargo.lock` 和 `26fdcac` 相同），複製到 qa 的 scratchpad。sha256 開頭 `1a09d28e3ff36901`，30872928 bytes（和 platform 報告的改後大小相同）。
- **日期：** 2026-12-17 06:09～06:16。
- **租約：** Disney+ 主租約 `DEF-DSN-PROGRESS-400R`（lead 核准，計畫 `wt/lead-build/qa-prog400r-plan.md`），06:15:58 歸還。
- **其他程序：** 使用者的 `omniplay-dev browse`（PID 44082）執行中。照決定 107 第 6 項記錄，沒有停止它。
- **判定：** 驗收 6 **PASS**。驗收 7 不適用（結果相符）。

### 步驟與結果

1. **選片（9335，不播放）：** 開「電影」頁（`/zh-hant/browse/movies`），31 個 `entity-` 連結。選第 1 個：`entity-46bee9e1-…`（`<title>`）。結束時開 `about:blank`。
2. **播放前（omniplay `browse`，06:10）：** 設定檔 #2，「繼續收看」排（第 21 排）前 5 個沒有這部片。
3. **播放（06:10:13～06:15:20）：** `play https://www.disneyplus.com/browse/entity-<uuid>`，`NFVIEW_UI_SCRIPT='300:key=q'`。經 `tools/nflease.py run --service disney` 與主 tree 的 `tools/headless.sh`。結束碼 0。
4. **播放後（omniplay `browse`，06:15，停止後約 1 分鐘）：** 「繼續收看」排第 1 個是這部片（`col=0`）。原本的前 4 個往後移 1 個。

| 項目 | 結果 |
|---|---|
| `progress fields` | `entityId=yes actionInfoBlock=yes playbackInfoBlock=yes subscriptionId=yes subject sessionId=yes profileId=yes`（6 項都是 `yes`） |
| 送出 | `playbackStarted sent` 1 次，`playbackHeartbeat sent` 9 次，`playbackEnded sent` 1 次（`license released` 之後） |
| `progress: HTTP` | 0 行（沒有 400，也沒有 202 的 `rejected`） |
| `progress userstate` | `progressPercentage=3 secondsRemaining=6765` |
| 片長 | `duration 7035.375` |
| 片長減 300 秒 | 6735.4 秒。和 `secondsRemaining` 差 29.6 秒，小於 60 秒 |
| 「繼續收看」排 | 播放後第 1 個（PASS，6.7 節第 3 項） |
| 播放 | 從 0 秒開始。`frames: shown=7179 dropped=2`，`span=299.74s`，`decode_errors=0`。第 300 秒按 `Q`，`license released`，`release_ms=8` |
| log | `Bearer`、`eyJ`、`hmac=`、`psid=`：0 行。E123、`LEASE WARN`：0 行 |

- `secondsRemaining` 6765 對應的位置是 270.4 秒。比停止的 300 秒早約 30 秒，可能是服務記錄最後 1 次 heartbeat 的位置 **[不確定]**。
- 改前（f88be48）的驗收 6 是 [不確定]。改後 `userstate` 有這部片的進度，「繼續收看」排也有這部片。

### 原始資料

- qa scratchpad 的 `prog400r/pick.mjs`、`prog400r/pick.json`、`prog400r/play.log`、`prog400r/before.log`、`prog400r/after1.log`（過濾後，本機，沒有 commit）。

## v0.5.0-rc.1 重測

- **版本：** v0.5.0-rc.1（`0121c5a4`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `af6eb69ae0a11b30`）
- **判定：** PASS（不用帳號的範圍，帳號實測另記）
- **日期：** 2026-12-17 23:42～23:43
- **執行環境：** 新的暫時 HOME 與 XDG_*，主 tree 的 tools/headless.sh，`OMNIPLAY_NO_AUDIO=1`。`NFVIEW_FAKE_PROGRESS_DELAY_MS=200`，假資料 rc 的 `tests/fixtures/browse`，Disney+ 分區播公開測試內容 Axinom cbcs。負載（loadavg 1 分鐘）16.50～12.39

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| 第 1 輪驗收 1～4（信封、身分、順序） | PASS | 引用 rc 的 `cargo test`（`docs/releases/v0.5.0-rc.1.log`）：`disney_play::tests::progress_batch_is_envelopes ... ok`、`progress_identity_is_linux_chrome ... ok`、`progress_envelope_order_and_values ... ok`、`me_has_subject_ids ... ok`、`subject_and_time ... ok`、`app_id_from_login_page ... ok`、`endpoints_from_config ... ok` |
| Redo 驗收 1～5 | PASS | `progress_ids_in_every_data ... ok`、`progress_start_batch_counts ... ok`、`progress_envelope_order_and_values ... ok`、`progress_202_logs_rejected_statuses ... ok`、`no_validate_diagnostic ... ok`、`progress_fields_and_userstate_lines ... ok` |
| Redo 其他 | PASS | `progress_account_side_requests ... ok`、`subscription_failure_keeps_reports ... ok`、`commands::browse::tests::disney_opener_opens ... ok` |
| `disney_play` 測試數量 | PASS | 42 項都是 `ok`（和 Redo 合併時的 42 項相同） |
| 假播放的進度事件（補充，冒煙測試） | PASS | Disney+ 分區第 1 部影集，`play pick season=1 episode=1`。`[browse] fake progress events of 200 ms`、`[disney] progress playbackStarted sent`、`license released report_ms=0 release_ms=4` 之後 `[disney] progress playbackEnded sent`、`[disney] progress: waited 0 ms for the last events`。`frames: shown=199 dropped=0`，`exit=0`，`panic` 0 行 |
| 全部測試 | PASS | 引用 rc 的 `cargo test`（`docs/releases/v0.5.0-rc.1.log`）：lib `test result: ok. 811 passed; 0 failed; 4 ignored`，`omniplay` 執行檔 `24 passed; 0 failed` |

冒煙測試的指令：

```
NFVIEW_FAKE_PROGRESS_DELAY_MS=200 \
NFVIEW_UI_SCRIPT='2:key=enter;3:key=down;3.5:key=down;4:key=down;4.5:key=down;5:key=enter;7:key=enter;20:key=q;23:key=q' \
  tools/headless.sh ~/.local/bin/omniplay-rc browse --fake <rc 的 tests/fixtures/browse>
```

- 假的 sender 只睡 200 ms，不送出，也不印信封內容。所以冒煙測試只確認開始與結束事件的流程，不驗信封的欄位。

### 帳號實測，qa 另做

- Redo 驗收 6、7（triage 6.7 節）：要 Disney+ 帳號與 lead 發的租約。看 `progress fields` 6 項 `yes`、`progress: HTTP` 0 行、`progress userstate` 的 `secondsRemaining` 和片長減播放秒數差 60 秒以內、「繼續收看」排第 1 個是這部片。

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
