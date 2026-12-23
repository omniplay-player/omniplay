# qa 報告：DEF-EPISODE-ROW-STALE（含 TD-USAGE-DSN-PROGRESS）

- **Issue：** #458（PR #459）
- **合併 commit：** `b2af9aa0`（0.10.0）
- **執行檔：** main `b2af9aa0` 用 `git archive` 取出後 build，32513768 bytes，和 platform 的報告相同。比較用的舊版是 `33c61dff`（UX-WIN-CDM-ERROR 合併後，同樣方式 build）。
- **日期：** 2026-12-23
- **方式：** issue #458 的驗收條件 (a)～(d) 與 `docs/usage.md`。Disney+ 與 Netflix 的假資料，新舊版各跑 1 次。真實 Disney+ 的畫面要 Disney+ 租約，見「未做」。
- **執行環境：** 每次用新的暫時 `HOME` 與 4 個 `XDG_*`。開視窗的指令加主 tree 的 `tools/headless.sh`。設 `OMNIPLAY_NO_AUDIO=1` 與 `NFVIEW_UI_LAYOUT=1`。視窗 1280x720。只用假資料，沒有送服務的請求。
- **假資料：** 從 `b2af9aa0` 取出 `tests/fixtures/browse` 到 qa 的暫存目錄，改 `disney-titles.json` 的「山城夜話」。repo 的檔案沒有改。各集片長 1500 秒。

| 組 | `current_episode` | 書籤 |
|---|---|---|
| A | 第 2 季第 3 集 | 第 3 集 1500 秒（看完），第 4 集 300 秒 |
| B | 第 2 季第 3 集 | 第 3 集 600 秒（沒看完，#456 的情況） |
| C | 第 1 季第 4 集（本季最後一集） | 第 4 集 1500 秒（看完） |

- **步驟：** 搜尋「山城夜話」，按 `Enter` 2 次開詳細頁。第 11 秒截圖。按 `Esc` 3 次，再按 `q` 2 次。Disney+ 的 3 組都加 `--fake-fail disney.current:0:100000`，讓 `card current` 失敗，和真實的 Disney+ 一樣。
- 8 次的結束碼都是 0。`panic`、`unknown action`、`script: bad` 都是 0 行。

## 結果：PASS（假資料）。真實 Disney+ 未做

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

## 未做

- 真實 Disney+ 的畫面（platform 報告的「其他」）。要 Disney+ 租約，只開詳細頁，不播放。
  - 需要 1 部「目前這一集已看完」的影集，才看得到本任務的改動。DSN-PROGRESS-READ 用的「我們的電影」第 12 集只看了約 29%，是 #456 的情況。
  - qa 會向 lead 申請租約，片由 lead 決定。
