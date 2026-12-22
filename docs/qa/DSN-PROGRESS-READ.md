# qa 報告：DSN-PROGRESS-READ

- **Issue：** #440（PR #441）
- **合併 commit：** `3adf6623`（0.8.0）
- **執行檔：** main `53397454` 用 `git archive` 取出後 build，31974048 bytes。`53397454` 包含本任務。
- **日期：** 2026-12-22
- **方式：** REQ-DSN-041 驗收 (1)～(5) 引用單元測試。驗收 (6) 用 Disney+ 租約（19:49～20:05，lead 發）與網頁版（9335）比對。

## 結果：PASS（(1)～(5)）。(6) 未驗證

| 條件 | log 或步驟 | 結果 |
|---|---|---|
| (1) 電影的書籤 | `disney_catalog::tests::details_movie_bookmark`、`bookmark_rules` 都是 ok（`docs/test-reports/.merge-PR-441.log`） | PASS |
| (2) 影集的目前這一集 | `details_show_current_episode` ok | PASS |
| (3) 1 季送 1 次 `userState` | `episodes_user_state` ok | PASS |
| (4) `userState` 失敗 | `episodes_user_state_fails` ok | PASS |
| (5) 繼續觀看 | `continue_watching_bookmarks` ok | PASS |
| 測試總數 | `.merge-PR-441.log`：`1043 passed; 0 failed; 4 ignored`，另一組 `24 passed` | PASS |
| (6) 帳號實測 | 見下方。omniplay 用的設定檔有 PIN，網頁版切不到同一個設定檔 | 未驗證 |

## 驗收 (6) 的經過

- omniplay 用 Disney+ 的第 2 個設定檔（`[disney] profile #2: already current`，共 3 個）。
- 9335 的網頁版原本用另一個設定檔。2 邊首頁有進度的片完全不同：
  - omniplay 首頁 row 1 有 5 張有進度的卡片。
  - 網頁版的「繼續觀看」有 4 部。網頁版首頁的回應中沒有 omniplay 那 5 部。
- qa 在網頁版點第 2 個設定檔。網頁版要求輸入 PIN。qa 照 lead 的指示按「取消」，沒有輸入。
- lead 決定這次不做比對（選 B）。qa 歸還租約，9335 改回 about:blank。沒有播放 Disney+。

設定檔不同時看到的事實（不能當作判定的依據）：

- omniplay 開米奇妙妙屋（`eb0bb177`）的詳細頁：`[disney] userState status=200 pids=26 states=26`。[推論] omniplay 用 `v1.10`，所以 `v1.10` 有 `userState`。log 沒有印版本，沒有確認。
- 同一個詳細頁：`play pick season=1 episode=1 … resume=false`，`progress=-`，集名列 `episode=no`。
- 網頁版（另一個設定檔）的同一部：播放鍵是「繼續」，第 1 季第 1 集 41%（`secondsRemaining` 923）。網頁版的 `POST userState` 送 15 個 pid，HTTP 200。
- 2 邊的設定檔不同，這個差別不判定問題。

## 其他

- 實測中 qa 誤播了 Netflix 1 集（19:50，81642112，11 秒，license 已釋放）。原因是腳本沒有先確認頁面狀態。經過與處理見 lead 的紀錄。之後的 Disney+ 執行都用有檢查的腳本：開到 Netflix 的詳細頁或出現播放就停止。
- 下次實測要先和使用者安排第 2 個設定檔的 PIN（lead 安排）。

## v0.8.0-rc.1：驗收 (6) 帳號實測

- **版本：** v0.8.0-rc.1（`9c0ecc6a`）
- **執行檔：** `~/.local/bin/omniplay-rc`（32008832 bytes，sha256 開頭 `e2048f3e18e79532`，`--version` 印 `omniplay 0.1.0 (9c0ecc6a)`）。`a25d367d` 到 `9c0ecc6a` 之間，`src/`、`tools/`、`Cargo` 都沒有改動。
- **日期：** 2026-12-23 07:20～07:41。Disney+ 租約 DSN-PROGRESS-READ（lead 發，07:18～08:03），07:40 歸還。
- **設定檔：** 2 邊都是 Disney+ 的第 2 個設定檔。omniplay 是 `[disney] profile #2: already current`。網頁版由使用者選第 2 個設定檔並輸入 PIN。
- **判定：** FAIL（集名列）。其他項目見下表。

### 網頁版的值

- 網頁版的值在 2026-12-22 21:2x 讀取。來源是使用者 Chrome（9222）的 1 個新分頁，只讀首頁的 DOM。
- 這些值不是在 omniplay 實測的 10 分鐘內讀的。
  - 07:23 qa 再開 1 個新分頁，頁面在登入頁。qa 沒有輸入。
  - lead 決定不再請使用者登入，改用 21:2x 的值。這個分頁已用 `Target.closeTarget` 關閉。
- 網頁版首頁「繼續觀看」共 15 張。比對用到的卡片：
  - 前 5 張依序是：醫到孤島愛上你（3）、子夜歸（89）、美國老爹（3）、賭金（64）、我的大叔（3）。括號內是進度條的值。
  - 第 11 張是我們的電影 第 1 季第 12 集，「還剩 51 分鐘」，進度條 28，集的 id 開頭 `1a8df11b`。

### 結果

| 項目 | omniplay-rc 的 log | 網頁版 | 結果 |
|---|---|---|---|
| `userState` | 我們的電影的詳細頁：`[disney] userState status=200 pids=12 states=12` | — | PASS |
| 目前這一集 | `play pick season=1 episode=12 id=1a8df11b… resume=true` | 第 1 季第 12 集，`1a8df11b` | PASS |
| 播放鍵的文字 | log 沒有印文字。程式的 `button()` 在 `resume=true` 時用「接續播放」。[推論] 畫面是「接續播放」。帳號的畫面不截圖，沒有直接確認 | 有進度 | PASS（推論） |
| 集名列 | `episode=no`。`card current request service=disney why=details ids=1`，回 `found=0` | 第 1 季第 12 集 | FAIL |
| 集清單中有進度的集 | log 不印各集的進度。帳號的畫面不截圖 | — | 未驗證 |
| 「繼續觀看」進度 | 首頁 row 1 的 5 張：0.8、90.1、1.1、64.2、0.1（`progress row=1`） | 3、89、3、64、3 | PASS |
| 「繼續觀看」順序 | 5 張的片和網頁版前 5 張相同，順序相同 | — | PASS |
| 播放的開始位置 | `play start position … start_s=1237 (bookmark)`。第 1 個畫面 `first_pts=1237.027` | 片長 4324.3 秒，還剩 51 分鐘，書籤約 1264 秒 | PASS（差 27 秒） |

- 「繼續觀看」的卡片：
  - log 只有畫面上的 5 張。其他 10 張沒有比對。
  - 5 張的片名用目錄快取的 id 與片名對照。
  - 3 張網頁值是 3，omniplay 是 0.8、1.1、0.1。差都在 3 以內。
  - [不確定] 網頁版的進度條可能有最小寬度，把小值顯示成 3。DOM 只有 `aria-valuenow` 這類的值，沒有確認。
- 集名列：
  - 詳細頁的版面行從開啟到 `Esc` 都是 `progress=- … episode=no`。`play pick` 之後沒有新的版面行。
  - 詳細頁的「目前的集」來自 `card current`。Disney+ 的回應是 `found=0`。
  - REQ-DSN-041 (1) 要求有了目前這一集的資料，Disney+ 也顯示「第 N 季第 M 集：集名」。`play pick` 已經有這一集的資料，集名列沒有顯示。
  - 2026-12-22 在另一個設定檔看到的 `progress=-`、`episode=no` 也是這個情形。
- 播放：
  - 1 次。從詳細頁的播放鍵開始，35 秒後按 `Esc`。
  - `[disney] playback kind=main`、`license 674 bytes`、`path=cdm scheme=cenc`。
  - `frames: shown=764 dropped=0 (0.00%) span=31.85s`。
  - `play end … via=Esc license released release_ms=11`。`cdm: nonmono=0 decode_errors=0`。
  - 進度送出：`playbackStarted`、`playbackHeartbeat`、`playbackEnded` 都是 `sent`。
  - 這部的書籤因此比網頁版讀到時多了約 33 秒。
- 網頁版的書籤：
  - 「還剩 51 分鐘」以分鐘為單位，書籤在 1234～1294 秒之間。omniplay 的 1237 秒在這個範圍內。
  - 進度條 28 換成秒是 1211 秒，差 26 秒。
- `E123`、`Quota` 都是 0 行。

### 執行的經過

- 5 次執行都用有檢查的腳本：
  - 每個 `Enter` 前確認 log 的頁面狀態。
  - 開到 Netflix 的詳細頁就停止。
  - 播放鍵以外出現播放也停止。
- r1：開詳細頁時多按 1 次 `Down`，開到另一部電影。只看詳細頁，沒有播放。
- r2 第 1 次：腳本的變數寫錯，沒有送 `Down`。在第 2 個 `Enter` 前，檢查發現焦點不對，停止了執行。沒有開詳細頁。
- r2 第 2 次：我們的電影的詳細頁，不播放。
- r3：播放，結果見上方。
- r4：預告，見 `docs/qa/UX-TRAILER-DSN.md`。
- 使用者的 omniplay-dev 在 r3、r4 開始前都沒有播放。它的 log 最後更新在 07:16。
- 執行時 omniplay 也送出 Netflix 的首頁與搜尋請求。沒有開 Netflix 的詳細頁，沒有 Netflix 的播放。
