# DEF-GH-RATELIMIT：看門狗在 xx:40 因 GitHub API 403 失敗（2 次）

- 回報：lead（`wt/lead-build/triage-gh-ratelimit.md`），2026-12-31。pm 登錄。
- 現象：`omniplay-watchdog.service`（`tools/patrol.py --act`）在 17:40:08 與 22:40:08 失敗。錯誤相同：`main: gh api ... exit 1: gh: API rate limit exceeded for user ID 5467467`。其他時段每 5 分鐘都成功。
- 結論（部分確定）：
  1. **這不是 REST 主額度（core 5000/h）用盡。** 失敗當下的用量與 lead 的快照對不上（第 1 節）。
  2. **錯誤訊息與 GitHub 的次要限制（secondary rate limit，突發流量）一致。** 2026-12-31 22:41 的 `gh api user` 回的 403 內文含「For more on scraping GitHub」，這是 GitHub 濫用與突發限制的固定文字。
  3. **是哪一個 client 造成突發，目前無法確定。** 記錄裡沒有每次呼叫的紀錄。第 3 節列出同一時刻的候選。
- 高風險：`tools/patrol.py` 屬於決定 259 第 6 項（流程工具）。改 patrol 時 pm 標「需 lead」，由 lead 寫技術段落。
- 依據的版本：main ce4ead6f（2026-12-30 19:15 的 commit）。patrol.py 最後修改為 f48c4470。
- 查證的限制：為避免加重限制，triage 只呼叫了 `gh api rate_limit` 一次（22:40:49）。之後 `gh api user` 與 `gh auth status` 都回 403，triage 停止所有 `gh` 呼叫。

## 1. 用量數字與失敗時間

| 時間 | 來源 | core 用量 | 說明 |
|---|---|---|---|
| 17:40:08 | 看門狗失敗 | — | 錯誤 |
| 17:40:20 | lead 快照 | 32/5000，重算 18:35:26 | 失敗後 12 秒 |
| 22:40:08 | 看門狗失敗 | — | 錯誤 |
| 22:40:14 | lead 快照 | 25/5000，重算 23:36:23 | 失敗後 6 秒 |
| 22:40:49 | triage | 25/5000 | 同一個視窗 |

- 重算時間 23:36:23 減 1 小時，即這個視窗從 22:36:23 開始。22:40:08 時視窗只開了約 4 分鐘，用量預期很低。核心額度不可能在這段時間耗盡，又在 6 秒內只剩 25。
- 失敗後幾秒的快照都低，GitHub 的計數也符合「沒有耗盡」。所以錯誤不是主額度的 403。
- 同一個視窗內，`rate_limit` 查得到，`gh api user` 卻回 403。這符合突發限制：限制看的是短時間內的請求數與同時連線數，不是每小時的總數。

## 2. 看門狗自己的用量

`tools/patrol.py` 每 5 分鐘執行 1 次（`omniplay-watchdog.timer`，`OnCalendar=*:0/5`）。`--act` 的 GitHub 呼叫：

- 每次都執行：`gh pr list`（第 ~583 行）、`gh issue list`（第 ~594 行）。
- 條件式：`main` 區塊（第 548～556 行）。`tags` 有值且 main 最後 commit 超過 `RELEASE_QUIET`（1 小時）時，每次執行都會呼叫 `commits/main`、`compare/<tag>...main`、`commits/<sha>/check-runs`。
  - main 最後 commit 是 2026-12-30 19:15，所以 22:40 時條件成立，這 3 個呼叫每 5 分鐘都會執行。
  - 這是 **不必要的重複呼叫**。main 沒有變動時，結果不會改變。

看門狗的錯誤文字 `repos/omniplay-[redacted]-runs` 結尾是 `-runs`，對應 `commits/<sha>/check-runs`，不是 lead 交接單寫的 `actions/runs`。`tools/patrol.py` 裡沒有 `actions/runs` 的呼叫（`rg` 確認）。`sh()` 的錯誤訊息只取前 3 個參數，`SECRET_RE` 把中間的 sha 換成 `[redacted]`，所以路徑顯示為 `repos/omniplay-[redacted]-runs`。失敗的呼叫是 release 區塊的 `check-runs`。

## 3. 同一時刻的其他呼叫者

xx:40:00 這一秒，同一台機器上有多個 timer 同時啟動（`systemctl --user list-timers`）：

- `omniplay-watchdog`（xx:40:00，`patrol.py`，呼叫 GitHub）
- `role-run-watchdog`（xx:40:08，secondary-quiz 的 `role_run.py`，未確認是否呼叫 GitHub）
- `secondary-quiz-requests`、`sq-onepipe-select`、`rbs-ceo-twitch`、`srwf-acc-notify-local`、`aipoke-health-notify`（xx:40:18）

這些 timer 的腳本有的呼叫網路服務，但 triage 只讀了部分腳本，沒有確認哪一個呼叫 `api.github.com`。
另外，herdr 裡的 Claude Code agent 也用同一個 `gh` 登入（keyring 的 `wusung`），它們的 `gh pr` 與 `gh issue` 呼叫不會出現在 timer 清單裡。

因此：xx:40 是 timer 集中的時刻，這是突發的可能來源。但沒有記錄能證明是哪一個呼叫造成。

## 4. 不是 token 問題

- `gh auth status` 顯示「The token in keyring is invalid」，但它的錯誤是 403 rate limit。這個 "invalid" 是驗證呼叫失敗後的誤判，不是 token 失效。
- `gh api user` 成功回傳過（user ID 5467467，與錯誤訊息的 ID 相同）。看門狗與 triage 用的是同一個身分。
- 不需要重新登入。不要執行 `gh auth refresh`，那會增加呼叫。

## 5. 修正方向

### 甲：減少 patrol 的重複呼叫（建議先做）

- 只在 main 的 sha 改變時，才呼叫 `compare` 與 `check-runs`。上一次的 sha 與結果存在 `state`，sha 不變就沿用。
- 效果：release 區塊從每 5 分鐘 3 次，降到 main 變動時才查。以目前的 main（2026-12-30 之後沒有新 commit）為例，每小時減少約 36 次呼叫。
- 限制：不解決其他 client 的突發。

### 乙：把限制當成警告（需要 lead）

- 錯誤訊息含 `rate limit`，或 HTTP 403/429 時，不直接失敗。仿照 `REMOTE_FAIL_MAX`，連續 2 次才算錯誤。
- 效果：單次突發不再讓 `OnFailure=` 觸發。
- 風險：如果限制長時間持續，要有上限，超過就回報。

### 丙：錯開 timer（不屬於 patrol，但最省）

- `omniplay-watchdog.timer` 改成 `*:2/5`（或加 `RandomizedDelaySec=60`），離開 xx:40:00 的群集。
- 這是 systemd 設定，不是程式。是否改，由 coordinator 或 lead 決定。

### 建議

甲與丙可以先做，風險低。乙需要 lead 寫技術段落，因為它改了 patrol 的錯誤語意（高風險第 6 項）。

## 6. 驗收條件

1. 甲：`tools/test_patrol.py` 新增測試。main sha 不變時，`compare` 與 `check-runs` 不呼叫。sha 改變時各呼叫 1 次。
2. 乙：假的 `gh` 回 `API rate limit exceeded`，連續 1 次：`patrol --act` 回 0，印 warning。連續 2 次：回 1。
3. 丙：`systemctl --user list-timers` 顯示 `omniplay-watchdog` 的 `NEXT` 不在 xx:40:00 上。
4. 修正後 24 小時內，看門狗的失敗次數為 0。有失敗時，記錄要含 `gh` 的完整錯誤與時間，足以判斷是哪一個呼叫。

## 7. 缺的資訊（下一次失敗時要記）

- 失敗時的 `X-RateLimit-Remaining`、`Retry-After` 標頭。`gh api -i` 會顯示，但 patrol 目前沒有記錄。
- 失敗當下正在執行的其他 `gh` 呼叫。可以用 `ps -eo pid,etimes,args | rg '\bgh\b'`，只記數量與子命令，不記參數值。
- 這些資料只能從下一次失敗取得，不要為了收集資料而主動重試。
