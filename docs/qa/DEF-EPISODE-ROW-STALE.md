# qa 報告：DEF-EPISODE-ROW-STALE（含 TD-USAGE-DSN-PROGRESS）

- **Issue：** #458（PR #459）
- **合併 commit：** `b2af9aa0`（0.10.0）
- **執行檔：** main `b2af9aa0` 用 `git archive` 取出後 build，32513768 bytes，和 platform 的報告相同。比較用的舊版是 `33c61dff`（UX-WIN-CDM-ERROR 合併後，同樣方式 build）。
- **日期：** 2026-12-23
- **方式：** issue #458 的驗收條件 (a)～(d) 與 `docs/usage.md`。Disney+ 與 Netflix 的假資料，新舊版各跑 1 次。真實 Disney+ 的畫面用 Disney+ 租約，見「Disney+ 帳號」。
- **執行環境：** 每次用新的暫時 `HOME` 與 4 個 `XDG_*`。開視窗的指令加主 tree 的 `tools/headless.sh`。設 `OMNIPLAY_NO_AUDIO=1` 與 `NFVIEW_UI_LAYOUT=1`。視窗 1280x720。只用假資料，沒有送服務的請求。
- **假資料：** 從 `b2af9aa0` 取出 `tests/fixtures/browse` 到 qa 的暫存目錄，改 `disney-titles.json` 的「山城夜話」。repo 的檔案沒有改。各集片長 1500 秒。

| 組 | `current_episode` | 書籤 |
|---|---|---|
| A | 第 2 季第 3 集 | 第 3 集 1500 秒（看完），第 4 集 300 秒 |
| B | 第 2 季第 3 集 | 第 3 集 600 秒（沒看完，#456 的情況） |
| C | 第 1 季第 4 集（本季最後一集） | 第 4 集 1500 秒（看完） |

- **步驟：** 搜尋「山城夜話」，按 `Enter` 2 次開詳細頁。第 11 秒截圖。按 `Esc` 3 次，再按 `q` 2 次。Disney+ 的 3 組都加 `--fake-fail disney.current:0:100000`，讓 `card current` 失敗，和真實的 Disney+ 一樣。
- 8 次的結束碼都是 0。`panic`、`unknown action`、`script: bad` 都是 0 行。

## 結果：PASS（假資料與 Disney+ 帳號）

| 條件 | 新版 `b2af9aa0` | 舊版 `33c61dff` | 結果 |
|---|---|---|---|
| (a) 目前這一集已看完（A） | `play pick season=2 episode=4 … resume=true`。`progress=0.200:5 分鐘/25 分鐘`，`episode=yes`。截圖：集名列「第 2 季第 4 集：第 4 集」，播放鍵「接續播放」 | `play pick` 相同。`progress=-`，`episode=no` | PASS |
| (c) 本季最後一集看完（C） | `play pick: season index=1 (next season)`，`play pick season=2 episode=1 … resume=false`。`progress=-`，`episode=yes`。截圖：集名列「第 2 季第 1 集：第 1 集」，播放鍵「播放」 | `play pick` 相同。`progress=-`，`episode=no` | PASS |
| #456 的情況不變（B） | `play pick season=2 episode=3 … resume=true`。`progress=0.400:10…`，`episode=yes` | 相同 | PASS |
| (b) 同一頁內看完，重新讀取後換集 | 引用單元測試 `details_own_current_watched_here`、`details_own_current_after_play` ok（platform 的報告） | — | PASS |
| (d) Netflix 不變 | 「詳細頁測試影集 目前這一集」（89205），不加 `--fake-fail`。`card current ready service=netflix ids=1 found=1`，`play pick season=2 episode=2 … resume=true`，`progress=0.111:5 分鐘/45…`，`episode=yes` | 相同 | PASS |
| (d) 單元測試 | `details_own_current`、`details_own_current_other_season`、`details_own_current_none`、`details_progress_fixtures` ok（platform 的報告） | — | PASS |
| build、test、clippy | `.merge-PR-459.log`：合計 1104＋29 passed，failed 0（前次 1100＋29） | — | PASS |
| TD-USAGE-DSN-PROGRESS | `docs/usage.md` 只改 1 句：舊句「沒有進度資料的服務（Disney+），播放鍵照『沒有進度』顯示。」改成「Disney+ 用服務的 `userState` 進度選集，規則和上面相同。詳細頁的左欄與進度行顯示要播的集。」 | — | PASS |

- 集名列與進度行的集，和 `play pick` 的集相同（規則 1）。A 的進度行用第 4 集自己的書籤 300 秒（規則 2）。
- C 的第 2 季第 1 集沒有書籤，所以沒有進度行，播放鍵是「播放」。
- Netflix 89205 的 `[browse]` 事件行，新舊版除了暫存目錄與 1 行非同步的先後次序，都相同。
- 截圖判讀後已刪除。

## Disney+ 帳號

- **租約：** Disney+ DEF-EPISODE-ROW-STALE（lead 發，09:44～09:59），09:47 歸還。
- **執行檔：** qa build 的 `b2af9aa0`。`tools/nflease.py run --service disney -- tools/headless.sh <執行檔> browse`。
- **片：** 子夜歸（lead 指定），第 2 個設定檔。只開詳細頁，不播放。
- **檢查腳本：** 和 `docs/qa/DSN-PROGRESS-READ.md` 相同。每個 `Enter` 前讀 log，焦點不是 Disney+ 搜尋結果的第 1 排就結束 omniplay。
- **判讀規則（lead）：**
  - 集名列與 `play pick` 都是第 2 集：走了「已看完換下一集」的路徑，PASS。
  - 都是第 1 集：是 #456 的情況，記為沒有驗到。
  - 2 者不一致：FAIL。

| 項目 | log 或截圖 |
|---|---|
| 開詳細頁 | `page=details open id=entity-6e54bf9d… kind=show` |
| `card current` | `card current ready service=disney ids=1 found=0` |
| `userState` | `[disney] userState status=200 pids=38 states=38 progress=1` |
| 播放鍵的集 | `play pick season=1 episode=2 id=8890e77b… resume=false` |
| 版面行 | `progress=-`，`episode=yes` |
| 截圖 | 集名列「第 1 季第 2 集：第二集」。播放鍵「播放」。沒有進度行 |

- 判定：PASS。集名列與 `play pick` 都是第 1 季第 2 集。
- `progress=1`：38 集中只有 1 集有書籤。網頁版「繼續觀看」的子夜歸是第 1 季第 1 集，「還剩 4 分鐘」，進度 89（2026-12-22 21:2x）。omniplay 首頁是 90.1%。
- [推論] Disney+ 給的目前這一集是第 1 集。這一集的書籤在片尾之後，所以視為看完，播放鍵與集名列換成第 2 集。log 沒有印目前這一集的 id，所以沒有直接確認。
- 第 2 集沒有書籤，所以沒有進度行，播放鍵是「播放」。
- 執行 3 次：
  - s1：Netflix 有 48 個結果，焦點不在 Disney+，在第 2 個 `Enter` 前停止。
  - s2：檢查的時間比 `Enter` 晚，詳細頁開啟後才檢查，檢查腳本結束了 omniplay。log 和 s3 相同。
  - s3：完成，結果如上表。
- 3 次的 `play request`、`license request`、`E123`、`Quota` 都是 0 行。截圖判讀後已刪除。

## v0.10.0-rc.1 重測

- **版本：** v0.10.0-rc.1（`0549f868`）
- **執行檔：** `~/.local/bin/omniplay-rc`（32514192 bytes，sha256 開頭 `196fb05448e000a6`，`--version` 印 `omniplay 0.1.0 (0549f868)`）
- **日期：** 2026-12-23 09:55
- **方式：** `handoff/RC-v0.10.0-pm.md` 第 2 節。用 rc.1 重跑 1 次假資料的 A 組（驗收 (a)），假資料、步驟與上方相同。`tests/fixtures` 在 `b2af9aa0` 到 `0549f868` 之間沒有改動。
- **判定：** PASS。
- 結果和 main `b2af9aa0` 相同：
  - `play pick season=2 episode=4 … resume=true`。
  - 版面行 `progress=0.200:5 分鐘/25 分鐘`，`episode=yes`。
  - 截圖：集名列「第 2 季第 4 集：第 4 集」，播放鍵「接續播放」。判讀後已刪除。
- 結束碼 0，`panic`、`unknown action`、`script: bad` 都是 0 行。
- Disney+ 帳號的結果引用上方「Disney+ 帳號」一節（commit `9356e23a`，main `b2af9aa0`）。`b2af9aa0` 到 `0549f868` 之間，`src/` 只改了 `mfprobe.rs` 與 `platform/windows/mfplay.rs`（Windows 建置用）。
