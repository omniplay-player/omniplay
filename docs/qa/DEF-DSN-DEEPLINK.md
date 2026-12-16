# qa 報告：DEF-DSN-DEEPLINK（Disney+ 網址 getDeeplink 回 400）

- **Issue／PR：** #182（PR #185，main 的 commit `cfcd4df`）
- **版本：** qa 用 `git archive cfcd4df` 自己 build 的 `omniplay`。比較用的 base 是 qa 同一天 M3（`7dc3e9f`）的結果。
- **日期：** 2026-12-16（執行時間 16:05:34 到 16:41:46）
- **判定：** PASS（`cargo test` 與 `--fake` 的範圍。真實帳號只有 `/play/` 網址的間接證據）

## 測試條件

- 只用 `--fake tests/fixtures/browse`（取自 `cfcd4df`）、Sintel 與 Axinom 的公開測試內容。本次沒有送 Netflix 或 Disney+ 的請求。沒有碰真實的 `~/.config/omniplay/`。
- 每組測試用新的暫時 `HOME`、`XDG_CONFIG_HOME`、`XDG_CACHE_HOME`、`XDG_DATA_HOME`，並設 `OMNIPLAY_NO_AUDIO=1`。
- 視窗都經主 tree 的 `tools/headless.sh` 開啟。操作只用 `NFVIEW_UI_SCRIPT` 的按鍵。
- regress 經 `tools/lowload.sh --max 99 --hold 1`（決定 79）。
- `--fake` 的 Disney+ opener 不經過 `getPage` 與 `getDeeplink`。本任務的修正主要用 `cargo test` 驗證。

## 結果

| 項目 | 操作 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins` | exit 0 |
| `cargo test` | `cargo test --release --locked` | exit 0。lib 422 passed、2 ignored、0 failed（M3 是 419）。`omniplay` 執行檔 17 passed |
| 報告第 5 節與 7.5 節的測試 | `cargo test` 中的 `disney_play` | `targets_from_urls_and_ids`、`play_url_uses_deeplink_id`、`playback_url_requests`、`page_playback_actions`、`catalog_episode_id_is_a_deeplink`、`uuid_v4_form` 都 ok。`disney_play` 共 14 個，全部 ok |
| D1-PLAY、D1-CATALOG 的測試 | `cargo test` | `disney_play` 14 個、`disney_catalog` 18 個，全部 ok |
| 條件 2：`REF_PLAY` 與 `playbackId` | `git grep -n -E 'REF_PLAY\|"playbackId"' cfcd4df -- src` | `REF_PLAY` 0 筆。`"playbackId"` 只在 `src/disney_play.rs:554`（`mediaPayload` 本文）與測試的 4 行 |
| `refIdType` 的值 | `git grep -o 'refIdType=...'` | 只有 `deeplinkId`。常數是 `REF_DEEPLINK: &str = "deeplinkId"` |
| `contextId` | `git grep -n contextId` | 只在說明與測試。測試確認送出的網址沒有 `contextId` |
| 文件 | `sttc_lint.mjs docs/usage.md` | `0 finding(s)` |
| M3 的 2 個服務播放 | M3 的只用按鍵腳本（Netflix 20 秒、`Esc`、Disney+ 20 秒、`Esc`、`Q`） | exit 0。`license released` 2 次（`release_ms=8`、`release_ms=6`），2 次都回到詳細頁。Disney+：`frames: shown=532 dropped=0`，`cdm: nonmono=0 decode_errors=0` |
| 和 M3 的 log 比較 | 去掉時間與暫時路徑後排序比較 | 行數 275 對 275。差異只有 ms 數值、非同步行的先後，與假資料路徑的寫法 |
| Disney+ 詳細頁播放 | 開 Disney+ 第 1 部（`kind=movie`），按播放，`Esc` | exit 0。`play service=disney`，`license released`，`release_ms=6`，回到詳細頁 |
| regress | `tools/regress.sh --base <M3 的結果>` | `summary pass=16 diff=0`，exit 0。`load_max=29.00` |
| log 搜尋 | 用 `rg -l` 搜尋所有 log 的 JWT 字首與 bearer token | 0 個檔案 |

## 說明

- 假資料的 Disney+ 第 1 部是電影。腳本原本要播集數，實際播的是電影。集數 id 的路徑只用 `catalog_episode_id_is_a_deeplink` 驗證。
- 真實帳號的間接證據：`docs/qa/DEF-DSN-MULTIMAP.md`（2026-12-16）。執行檔是 `c451297`，包含 `cfcd4df` 與 `2ba4543`。
- 那次用 `play` 播 `/play/<UUID>` 網址。log 有 `[play] service=disney title <UUID> (deeplink)`，沒有 `getDeeplink` 的錯誤。之後讀到播放清單，license 674 bytes。結束時有 `license released`。
- 那次的執行檔也含 DEF-DSN-MEDIA 的修正，所以只能證明 2 個修正合起來有效。
- regress 時本機負載高（`load_max=29.00`）。所有項目都通過門檻，依決定 79 採用。

## 沒有驗證的項目

- clippy：qa 沒有重跑。以 platform 的結果為準：exit 0（`docs/test-reports/DEF-DSN-DEEPLINK.md`）。
- 詳細頁網址 `/browse/entity-<UUID>` 的真實播放（先查 `getPage`）：沒有實測。只用 `cargo test` 驗證。
- 選片畫面播放真實的 Disney+ 集數（`deeplinkId` 的 id）：沒有實測。
- 有語系與 query 的網址（例如 `/zh-hant/play/<UUID>?contextId=...`）：真實播放用的是沒有語系的網址。解析只用 `cargo test` 驗證。

## v0.4.0-rc.1 重測

- **版本：** v0.4.0-rc.1（`526e24b`）
- **執行檔：** `~/.local/bin/omniplay-rc`（`/home/foxdie/.local/opt/omniplay/v0.4.0-rc.1/omniplay`，sha256 開頭 `7948add908d8798e`）
- **判定：** PASS（不用帳號的範圍）
- **日期：** 2026-12-17 00:35～00:37
- **執行環境：** 每組用新的暫時 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME`。設 `OMNIPLAY_NO_AUDIO=1`。視窗經主 tree 的 `tools/headless.sh`，操作只用 `NFVIEW_UI_SCRIPT` 的按鍵。假資料是 `526e24b` 的 `tests/fixtures/browse`。負載（`/proc/loadavg` 1 分鐘值）32.91～35.33。沒有送 Netflix 或 Disney+ 的請求。
- **按鍵腳本的調整：** rc 有 P2 的設定檔選單。啟動後 Netflix 先顯示選單。所以 2 個服務的腳本在 4 秒多按 1 次 Enter（選第 1 個設定檔），之後的步驟都延後 2 秒。詳細頁的腳本在 3 秒多按 1 次 Enter。

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| `cargo test`（`disney_play`、`disney_catalog`） | PASS | rc 的 `cargo test --release --locked`（platform，`docs/releases/v0.4.0-rc.1.log`，`526e24b`）：lib 587 passed，0 failed，4 ignored。omniplay bin 19 passed。rc 沒有跑 clippy，clippy 以合併時 platform 的結果為準 |
| 條件 2：`REF_PLAY` 與 `playbackId` | PASS | `git grep -n -E 'REF_PLAY\|"playbackId"' 526e24b -- src`：`REF_PLAY` 0 筆。`"playbackId"` 只在 `src/disney_play.rs:610`（`mediaPayload` 本文）與測試的 6 行 |
| `refIdType` 的值 | PASS | 只有 `refIdType=deeplinkId`（9 筆）。常數是 `REF_DEEPLINK: &str = "deeplinkId"` |
| `contextId` | PASS | 5 行，都是說明與測試。測試確認送出的網址沒有 `contextId` |
| 文件 | PASS | `526e24b` 的 `docs/usage.md`：`sttc_lint.mjs` `0 finding(s)` |
| 2 個服務播放 | PASS | 結束碼 0。Netflix（Sintel）與 Disney+（Axinom）各播 1 次，按 `Esc` 結束。`license released` 2 次（`release_ms=30`、`release_ms=9`），2 次都回到詳細頁。Disney+：`frames: shown=520 dropped=0`，`cdm: nonmono=0 decode_errors=0` |
| 和 `2ba4543` 的 log 比較 | PASS | 行數 275 對 294。去掉時間與暫時路徑後，差異有 4 類：設定檔選單（P2）、`catalog_cache` 寫入（M5）、`services enabled`（M6）、HLS 的 `map` 與 `moofs` 行（DEF-DSN-MULTIMAP、DEF-DSN-MULTIMOOF），其他只有 ms 數值。播放、license、回詳細頁的行都相同 |
| Disney+ 詳細頁播放 | PASS | 開 Disney+ 第 1 部（`kind=movie`），按播放，`Esc`。結束碼 0。`play service=disney`，`license released`，`release_ms=15`，回到詳細頁 |
| regress | PASS | qa-2 的 rc regress：`summary pass=16 diff=0`，`load_max=35.45 lowload=1`（`--max 99 --hold 1`，`--base` 是 platform 的 m187 結果） |
| log 搜尋 | PASS | 所有 log 的 JWT 字首與 bearer token：0 個檔案 |

### 沒有重測的項目

- 真實帳號的播放（`/play/` 網址、詳細頁網址、集數、有語系的網址）：要用 Disney+ 帳號。原報告也只有間接證據。本任務不在 qa 的帳號清單，由 qa-2 轉給 qa 判斷。

### 原始資料

- 記錄：qa-2 scratchpad 的 `B1/browse2/two.log`、`ep.log`、`two.norm`、`two-mm.norm`、`B1/docs.txt`。
- 腳本：`B1/browse2.sh`（從 qa 的 `dd.sh`、`mm.sh` 改寫）。

### 帳號實測（qa，第 2 段）

- **租約與執行檔：** 第 2 段 `RC-v0.4.0-seg2`。`omniplay-rc`（sha256 開頭 `7948add908d8798e`），經主 tree 的 `tools/headless.sh`。使用者的 `omniplay-dev browse`（PID 22373）執行中，照決定 107 第 6 項不算佔用。
- **判定：** PASS（log 的間接證據）
- `play` 指令：DSN-SYNC-1 第 2、3 次有 `[play] service=disney title <id> (deeplink)`，接著取得 license，播放正常。
- 詳細頁播放：b、d、e 從 `browse` 的詳細頁播放，都取得 license 與 `license released`。e 回到詳細頁 `season=0 episode=0`。
- deeplink 的錯誤行：0 行。
