# qa 報告：PLAY-VOLUME-REMEMBER 驗收 4（帳號實測）

- **Issue：** #301（PR #304）
- **合併 commit：** `bd5e42a`。執行檔：main `fb1184d` 的 release build，用 `git archive` 取出後 build，30950656 bytes（和 platform 報告的大小相同）。
- **日期：** 2026-12-17
- **方式：** Netflix 與 Disney+ 租約（lead 發）。`nflease.py run [--service disney] -- tools/headless.sh <執行檔> play <id>`，設 `OMNIPLAY_NO_AUDIO=1`。每次約 15 秒，用 `NFVIEW_UI_SCRIPT` 按鍵後按 `q`。用真實的設定目錄，qa 沒有讀 `settings.json`，只看 log 的 `[ui] volume` 行。

## 結果：PASS

| 順序 | 服務 | log | 判讀 |
|---|---|---|---|
| 1（18:31） | Netflix 81697783 | `warning: saved volume not used (no saved volume); default used`，`volume restored=100 muted=false`。下鍵 2 次：`volume=90%`、`volume=80%`。`volume saved=80 muted=false` | 原本沒有存過音量（V0 = 預設 100） |
| 2（18:32） | Disney+（DEF-DSN-MULTIMAP 的那一集） | `volume restored=80 muted=false`。上鍵 1 次：`volume=90%`。`volume saved=90 muted=false` | Netflix 改的音量，Disney+ 沿用 |
| 3（18:37） | Netflix 81697783 | `volume restored=90 muted=false`。上鍵 1 次：`volume=100%`。`volume saved=100 muted=false` | Disney+ 改的音量，Netflix 沿用 |

- license：Netflix 2 次都是 `license ok` 1 行、`license released` 1 行。Disney+ 有 `[disney] license 674 bytes` 與 `license released`。沒有 E123、Quota、LEASE WARN。log 沒有 `panic`。
- 結束時音量是 100，不靜音，和開始時的預設值相同。`settings.json` 現在多了 `volume` 與 `muted` 2 個鍵，值等於預設值。
- 第 3 次在第 1 次結束 334 秒後開始（Netflix 的 300 秒間隔）。

## 原始資料

- qa scratchpad 的 `card/n1.log`、`card/d1.log`、`card/n2.log`（過濾後），本機，沒有 commit。
