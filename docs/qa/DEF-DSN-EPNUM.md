# qa 報告：DEF-DSN-EPNUM 驗收 2、3（Disney+ 帳號實測）

- **Issue：** #296（PR #299）
- **合併 commit：** `4332a16`。執行檔：main `e0f5dc5` 的 release build，用 `git archive` 取出後 build，30948016 bytes。
- **日期：** 2026-12-17
- **方式：** Disney+ 租約（lead 發）。`nflease.py run --service disney -- tools/headless.sh <執行檔> browse` 開 1 次。按鍵腳本用下方向鍵移到 Disney+ 分區的 row 21，依序開第 2～5 張卡片的詳細頁，各停 12 秒。沒有播放。
- **截圖：** 沒有截圖（lead 決定）。只用 log 判讀。畫面上的集清單由使用者在自己的 `omniplay-dev browse` 確認。

## 結果：PASS（集清單的畫面由使用者確認）

| 驗收 | 片子（entity id 前 8 碼） | log | 判讀 |
|---|---|---|---|
| 2 使用者回報的影集 | `3f1e307c` | `seasons count=1`，`season index=0 number=1`。`[disney] getSeason: episode number is a string`。沒有 `episode number by position` 行。`play pick season=1 episode=1`，這一集的 id 前 8 碼是 `2d917eb1`（和 triage 記的 deeplink id 相同） | 集數從欄位讀到，欄位值是字串。播放鍵是第 1 季第 1 集 |
| 3 另 1 部影集 | `deffbf55` | `seasons count=1`，`number=1`。沒有 `by position` 行。`play pick season=1 episode=1` | 集數不是 0 |
| 3 另 1 部影集 | `2ec24dc1` | 同上，`play pick season=1 episode=1` | 集數不是 0 |
| — | `e98a054e` | 電影，沒有季 | 不適用 |

- `is a string` 行每個程序只記 1 次。第 2、3 部的欄位是不是字串，log 讀不出來。
- `by position` 行 0 行，所以沒有 `visuals` 欄位清單。triage 不用依它更新 `docs/disney/research.md`。欄位值是字串這點可以補進去。
- 集清單是 1、2、3、4：log 只記焦點的序號，不記集數。這一項由使用者確認畫面。
- 開詳細頁時 log 有 `page=details kind=show (card=episode)`：首頁卡片的種類和詳細頁不同時，程式照詳細頁改正（DEF-DSN-SHOWKIND 的行為）。
- license：`license ok` 0 行。log 沒有 `panic`。

## 原始資料

- qa scratchpad 的 `card/dsn.log`，本機，沒有 commit。

## v0.5.0-rc.1 重測

- **版本：** v0.5.0-rc.1（`0121c5a4`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `af6eb69ae0a11b30`）
- **判定：** PASS（不用帳號的範圍，帳號實測另記）
- **日期：** 2026-12-17 23:37（只讀檢查）
- **執行環境：** 沒有用執行檔重做（見下方）。只讀 rc 的 `cargo test` log

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| 1 集數欄位：數字、字串 `"2"`、`episodeSequenceNumber` | PASS | 引用 rc 的 `cargo test`（`docs/releases/v0.5.0-rc.1.log`）：`disney_catalog::tests::episode_number_fields ... ok`、`number_or_string ... ok` |
| 1 沒有集數欄位時用位置（`offset` 3 → 4、5、6），log 有 `by position (3/3)`，沒有值 | PASS | `episode_number_by_position ... ok`。rc 原始碼中這個測試的期望值是 `[(2, 4), (2, 5), (2, 6)]` |
| 1 沒有季數欄位，季名讀出季數 2 | PASS | 同 `episode_number_by_position`：期望值的季數是 2，季數來自季名 |
| 1 略過沒有 `deeplinkId` 的項目後位置仍正確 | PASS | `episode_number_position_counts_skipped ... ok` |
| 1 分頁 | PASS | `episodes_paging ... ok` |
| 全部測試 | PASS | 引用 rc 的 `cargo test`（`docs/releases/v0.5.0-rc.1.log`）：lib `test result: ok. 811 passed; 0 failed; 4 ignored`，`omniplay` 執行檔 `24 passed; 0 failed` |

- 沒有用執行檔重做：`--fake` 的 Disney+ 假目錄讀自己的 JSON（`disney-titles*.json`），不經過 `getSeason` 回應的解析，所以測不到本任務的改動。

### 帳號實測，qa 另做

- triage 第 5 節驗收 2、3：要 Disney+ 帳號（不播放）。開使用者回報的影集詳細頁，集清單是 1、2、3、4，播放鍵是第 1 季第 1 集。另開 1 部集數正常的影集，集數不變。看 log 的 `episode number by position` 與 `is a string` 行。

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
