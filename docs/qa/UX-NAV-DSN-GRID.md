# qa 報告：UX-NAV-DSN-GRID

- **Issue：** #561（PR #564）
- **合併 commit：** `01a51cff`（0.20.0）。測試報告 `docs/test-reports/UX-NAV-DSN-GRID.md`。
- **執行檔：** main `00afe503`（包含 `01a51cff`），用 `git archive` 取出後 build（33173168 bytes）。
- **日期：** 2026-12-24
- **判定：** 未完成。假資料 (1)～(8) PASS。Disney+ 實測 (10) 只做了一部分：
  - 分頁數、第 1 個分頁的張數和網頁版相同。
  - 第 2 個分頁沒有點到。原因是 Netflix 的排一直往下載入，把 Disney+ 的格狀頁往下推。見「Disney+ 實測」。

## 方式（假資料）

- 指令：主 tree 的 `tools/headless.sh` 加 `browse --fake <00afe503 的 tests/fixtures/browse>`。每次執行都設暫時的 `HOME` 與 XDG 變數，加 `NFVIEW_UI_LAYOUT=1`、`OMNIPLAY_NO_AUDIO=1`。
- 「電影」頁的上方是 Netflix 的區段（主打區與 7 排），Disney+ 的格狀頁在最下面。滾輪往下 12 格（捲到 1440）後，分頁列在 `bar=48,429,1184,56`。分頁的位置取自這一行的 `rects=`。
- 截圖只存在 qa 的暫存目錄，沒有進 repo。

## 結果（REQ-UX-090，假資料）

| 驗收項目 | 結果 | 判定 |
|---|---|---|
| (1) 開「電影」頁 | `[fake] gridpage page=movies tabs=3`，`[disney] grid set tab=0 items=31 more=0`。截圖是格狀，有「電影」標題與 3 個分頁，第 1 個選取中 | PASS |
| (2) 點第 2 個分頁 | 0.050 秒後 `grid tab=1 ask`，同一刻 `grid set tab=1 items=48 more=1`，`sel=1`。截圖的卡片換成第 2 個分頁 | PASS |
| (3) 第 2 個分頁捲到底 | `gridset tab=1 after=yes items=48`（共 96），再 1 次 `after=yes items=4`（共 100，`more=no`）。之後再捲到底，沒有新的 `gridset` | PASS |
| (4) 第 3 個分頁 | `grid set tab=2 items=0 more=0`。截圖寫「這個分類目前沒有內容」，和假資料的 `empty` 相同 | PASS |
| (5) 點卡片 | 點第 1 張：`page=details open id=entity-…0001 kind=movie` | PASS |
| (5) `Enter` | 從 Netflix 的最後 1 排按 `↓` 到格狀頁的第 1 行（`focus row=7 col=0`），`Enter`：`page=details open id=entity-…0001` | PASS |
| (5) `Esc` 回來 | `page=home back top=5`，`focus row=7 col=0`。回來後沒有 `scroll page` 行（捲動位置沒變），分頁仍是原本的分頁 | PASS |
| (6) 回到第 1 個分頁 | `grid tab=0 cached`，沒有新的 `gridset` | PASS |
| (7) 視窗寬 700（`OMNIPLAY_WINDOW_SIZE=700x720`）的「影集」頁 | 11 個分頁，只看得到前 6 個。點右邊的捲動按鈕 3 次，看得到第 6～11 個。點最後 1 個：`grid set tab=10 items=12 more=0` | PASS |
| (8) `set` 請求失敗（`--fake-fail disney.gridset:8:30`） | 點第 2 個分頁：`error page=movies grid set tab=1 (catalog: network error (3 retries failed))`，只有 1 行。`sel=0`，留在第 1 個分頁 | PASS |
| log 不印名稱 | `grid` 的行只有序號與張數 | PASS |

## Disney+ 實測

- **租約：** UX-NAV-DSN-GRID（Disney+），2026-12-24。用 `tools/nflease.py run --service disney` 執行 4 次 `browse`，11:04 歸還。不播放。omniplay 的 Disney+ 設定檔是 #3。
- **網頁版：** 9336 的 Chrome 開在 `tools/headless.sh` 裡，CDP 只讀。開電影頁，點第 2 個分頁，捲到底 3 次。只比對 `after` 的值是否相同，不記錄游標的值。做完用 `/json/close` 關閉分頁，沒有登出。

| 項目 | omniplay | 網頁版 | 判定 |
|---|---|---|---|
| 電影頁的分頁數 | `grid tabs=17` | 17 個 | PASS |
| 影集頁的分頁數 | `grid tabs=11` | 11 個（REQ 的記錄） | PASS |
| 第 1 個分頁 | `grid set tab=0 items=31 more=0` | 31 張，`hasMore` false | PASS |
| `page` 請求的查詢鍵 | 設計文件：`enhancedContainersLimit` 0，`limit` 48 | `disableSmartFocus` true，`enhancedContainersLimit` 0，`limit` 48 | 相同 |
| `set` 請求的查詢鍵 | 見設計文件第 7 節 | 8 個鍵相同。`limit` 48，`pageStyle` `standard_emphasis_with_navigation`，`setStyle` `standard_art_dense`，`skipEligibilityCheck` false | 相同 |
| 第 2 個分頁捲到底 | 沒有做成（見下面） | 48、48、48、34 張，最後 `hasMore` false | 未測 |
| `after` 的值 | 不能從 log 看到 | 3 次都等於上一次回應 `data.set` 下的 `cursorPagination.next` | 網頁版確認 |

- 網頁版回應的 `data.set.pagination` 只有 `hasMore`、`hasPrev`、`currentOffset`、`totalCount`，沒有 `cursorPagination`。游標在 `data.set.cursorPagination.next`。REQ 的 [不確定] 可以拿掉，但要寫明這個位置。
- **第 2 個分頁沒有點到：**
  - 「電影」頁的 Disney+ 格狀頁在 Netflix 區段的下面。Netflix 的電影頁一開始有 7 排，往下捲會再載入更多排（每次 8 排，最多約 48 排）。
  - 第 4 次執行先捲到分頁列在 `bar=48,309` 的位置。10.676 秒時 Netflix 載入 8 排（`page=movies more ready rows=8 total=15`），把格狀頁往下推。11.700 秒點分頁時，點到的是 Netflix 的第 8 排，開了 Netflix 的詳細頁。
  - 也就是說，在真的帳號上，要捲過所有 Netflix 的排，才到得了 Disney+ 的格狀頁。捲的途中 Netflix 一直載入，格狀頁一直往下移。
  - 第 1～3 次執行：第 1 次只捲動觀察位置。第 2 次腳本少了開「電影」頁那一步，只開了「影集」頁。第 3 次點在開頁時的分頁位置，那時 Netflix 的主打區已經蓋在上面，開了 Netflix 的詳細頁。
- 4 次執行都沒有 manifest、license、`E123` 的行。

## 其他

- 設計文件第 3 節寫「切換分頁時，焦點到這個分頁的第 1 張卡片」。假資料點第 2 個分頁後，焦點仍在 Netflix 的排（`focus tile=48,233`），按 `Enter` 開的是 Netflix 的片（81060）。REQ 沒有這一條，只記錄。
- 第 1 次試點卡片時先停留再點。卡片已經展開，點到「播放」鈕，開始播放假資料的片。之後改成不停留直接點。
- 請 lead 判斷：同一頁有 2 個服務時，Disney+ 的格狀頁放在 Netflix 所有的排後面，是否符合 REQ-UX-090 的用意。
