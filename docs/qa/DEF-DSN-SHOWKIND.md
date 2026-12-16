# qa 報告：DEF-DSN-SHOWKIND

- **Issue／PR：** issue #232，PR #237（合併 commit `4ec81d7`）
- **版本：** qa 用 `git archive 4ec81d7` 自己 build 的 `omniplay`。sha256 開頭 `44bfb66a3a1773a6`，和 platform 放的 `~/.local/opt/omniplay-dev/4ec81d7/omniplay` 相同。
- **日期：** 2026-12-16（19:25～19:44）
- **判定：** PASS（不用帳號的範圍）。真實的「暴君」還沒確認，等 DSN-ACCT-1。

## 測試條件

- 只用 `--fake tests/fixtures/browse`（取自 `4ec81d7`）。沒有送 Netflix 或 Disney+ 的請求。
- 每次用新的暫時 `HOME` 與 `XDG_*`，設 `OMNIPLAY_NO_AUDIO=1`。開視窗的指令都加主 tree 的 `tools/headless.sh`，外面加 `timeout -s TERM`。
- 操作只用 `NFVIEW_UI_SCRIPT` 的按鍵。截圖留在 qa 的 scratchpad。

## 結果

| 驗收 | 操作 | 結果 |
|---|---|---|
| 3：`cargo test` | `cargo test --release --locked` | exit 0。lib 572 passed、4 ignored、0 failed（合併前 564）。`omniplay` 執行檔 19 passed |
| 1：T1～T7 | 同上 | `showkind_card_movie_details_show`、`showkind_card_show_details_movie`、`showkind_late_seasons_dropped`、`showkind_details_unknown_keeps_card`、`showkind_stale_details_reply`、`showkind_relogin_play_waits_for_episodes`、`showkind_netflix_unchanged`、`details_show_with_runtime_is_show` 都是 ok |
| 2：卡片是電影、詳細資料是影集 | PR #237 的按鍵腳本：`/` 搜尋「潮汐對照組」，開詳細頁，播放 | exit 0。log 依序：`page=details open ... kind=movie`、`page=details kind=show (card=movie)`、`seasons count=2`、`page=episodes ready ... season=1 count=3`、`play request id=entity-…-000000009101`（第 1 季第 1 集）、`play end ... license released` |
| 2：截圖 | `2-details.png` | 「2024 · 普遍級 · 68 分鐘 · 2 季」，季選單「第 1 季」「第 2 季」，集清單第 1～3 集，焦點在第 1 集 |
| 搜尋 | 同上 | Disney+ 1 筆。Netflix 0 筆，顯示「沒有結果」 |
| Netflix 播放不變 | 首頁第 1 張 Netflix 卡片，開詳細頁、播放、`Esc`，base（`62ad90a`）與新版 | 2 版都 exit 0，114 行，`license released` 1 次，`page=details kind=` 0 行。去掉數字後，只差暫時目錄的路徑 |
| REQ-MSV-061 | 用 REQ-MSV-061 的 2 個搜尋式搜尋所有 log | 0 個檔案 |

## 沒有驗證的項目

- 真實的「暴君」（卡片是電影，詳細資料是影集）：在 DSN-ACCT-1 的 SHOWKIND 觀察與選片畫面確認，結果補進本報告。
- clippy、regress：qa 沒有重跑，以 platform 的結果為準（`docs/test-reports/DEF-DSN-SHOWKIND.md`）。

## v0.4.0-rc.1 重測

- **版本：** v0.4.0-rc.1（`526e24b`）
- **執行檔：** `~/.local/bin/omniplay-rc`（`/home/foxdie/.local/opt/omniplay/v0.4.0-rc.1/omniplay`，sha256 開頭 `7948add908d8798e`）
- **判定：** PASS（不用帳號的範圍），帳號實測待 qa
- **日期：** 2026-12-17 00:42～00:43
- **執行環境：** 每次用新的暫時 `HOME` 與 `XDG_*`，設 `OMNIPLAY_NO_AUDIO=1`。開視窗的指令加主 tree 的 `tools/headless.sh`，外面加 `timeout -s TERM`。fixture 取自 `526e24b`（和 `4ec81d7` 相同）。load 19.79～19.88。沒有送 Netflix 或 Disney+ 的請求。

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| 1 T1～T7、3 `cargo test` | PASS | rc 的 `cargo test --release --locked`（platform，`docs/releases/v0.4.0-rc.1.log`，`526e24b`）：lib 587 passed，0 failed，4 ignored。omniplay bin 19 passed。rc 沒有跑 clippy，clippy 以合併時 platform 的結果為準 |
| 2 卡片是電影、詳細資料是影集 | PASS | 和 qa 相同的按鍵腳本。結束碼 0。log 依序：`page=details open ... kind=movie`、`page=details kind=show (card=movie)`、`seasons count=2`、`page=episodes ready ... season=1 count=3`、`play request id=entity-…-000000009101`、`play end ... license released` |
| 2 截圖 | PASS | 和 qa 的 `4ec81d7` 截圖逐像素比較：詳細頁 `AE=0`，第 2 集焦點 `AE=0`。搜尋頁 `AE=844.912`（0.09%） |
| 搜尋 | PASS | Disney+ `count=1`。Netflix `count=0 (沒有結果)` |
| Netflix 播放不變 | PASS | 結束碼 0。114 行（qa 也是 114 行）。`license released` 1 次，`page=details kind=` 0 行。去掉數字後和 qa 的 log 比較：0 行差異 |
| REQ-MSV-061 | PASS | 本次所有 log 搜尋 `eyJ`、`Bearer <字>`、`hmac=`、`psid=`、`aid=`、`did=`：0 個檔 |
| clippy、regress | PASS | qa-2 的 rc regress：`summary pass=16 diff=0`，`load_max=35.45 lowload=1`（`--max 99 --hold 1`，`--base` 是 platform 的 m187 結果） |

### 沒有重測的項目

- 真實的「卡片是電影，詳細資料是影集」：要 Disney+ 帳號。

### 帳號實測

**[待 qa 帳號實測]**
