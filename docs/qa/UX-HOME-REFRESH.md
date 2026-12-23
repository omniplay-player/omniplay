# qa 報告：UX-HOME-REFRESH

- **Issue：** #527（PR #531）
- **合併 commit：** `ca73e98f`（0.17.0）。測試報告 `docs/test-reports/UX-HOME-REFRESH.md`。
- **版本：** v0.17.0-rc.1（`381227e2`）。`381227e2` 與 `ca73e98f` 的 `src`、`tests`、`cdm`、`Cargo.toml`、`Cargo.lock` 相同。
- **日期：** 2026-12-24
- **判定：** FAIL。假資料的項目都 PASS。Netflix 實測的 (10) FAIL：`UpdatePage` 的結果是 `error`。

## 方式（假資料）

- 執行檔：`~/.local/bin/omniplay-rc`（`omniplay 0.1.0 (381227e2)`）。
- 指令：主 tree 的 `tools/headless.sh` 加 `omniplay-rc browse --fake <fixture>`。每次執行都設暫時的 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME`、`XDG_STATE_HOME`，加 `NFVIEW_UI_LAYOUT=1` 與 `OMNIPLAY_NO_AUDIO=1`。
- fixture：`ca73e98f` 的 `tests/fixtures/browse`。只改 `config.json`，另做 6 份：

| 名稱 | `config.json` 的差異 |
|---|---|
| base | 和 repo 相同：`page_events {exit_player: true, timeout_s: 3600}` |
| mod | 加 `update_page {context: continueWatching, items: [81145, 81034, 81065, 81016, 81030]}` |
| t10、t15 | `timeout_s` 是 10、15 |
| noev | 沒有 `page_events` |
| fail | `fail` 加 `{op: update, from_s: 0, to_s: 999}` |
| nocw | `home.json` 拿掉「繼續觀看」排（11 排變 10 排） |

- 首頁載入完成約在第 4.0 秒。「繼續觀看」原本的順序是 81034、81145、81016、81065、81030，進度 5%、10%、15%、20%、25%。
- 進度條用 `[ui] layout progress` 行的比例判斷。順序用截圖的海報判斷。

## 結果

| 驗收項目 | 結果 | 判定 |
|---|---|---|
| (1) 從首頁播放，`Esc` 回來，沒有 `modifiedPage` | base：從主打區播 81005 約 10 秒。第 18.017 秒 `play end`，接著 1 行 `page update event=exit-player result=unchanged`，在同一秒內。排沒有重讀。順序只因 (7) 的本機更新改變：81005 插在第 1 位，其他往後移 1 位 | PASS |
| (2) 有 `modifiedPage` | mod：`result=modified`，第 18.014 秒（回來後 4 ms）已換排。截圖的順序是 81145、81034、81065、81016、81030，和假回應相同。排的長度顯示 5/5。焦點在主打區的播放鍵，和播放前相同 | PASS |
| (3) 從詳細頁播放後回到詳細頁 | base：從「繼續觀看」第 3 張（81016）開詳細頁播放。回到詳細頁時有 1 行 `result=unchanged` | PASS |
| (4) 計時事件 | t10：第 6.4 秒展開 81145 的卡片，有 `[fake] detailmodal id=81145`。載入後 10 秒（第 14 秒）有 `page refresh event=timeout`，排和假資料相同。第 17.4 秒再展開 81145，有新的 `detailmodal`（快取已清） | PASS |
| (5) 計時事件到時間時正在播放 | t15：到時間約在第 19 秒，這時正在播放，log 沒有 `page refresh`。第 30.008 秒 `Esc` 回來，馬上有 `page refresh event=timeout`。重讀後進度回到假資料的值（5%～25%） | PASS |
| (6) 首頁資料沒有事件 | noev：回來後沒有 `page update`。`home progress local ... row=inserted` 照樣有（(7) h） | PASS |
| (7) `UpdatePage` 失敗 | fail：`[fake] update failed (injected) at 18.131s`，接著 1 行 `result=error`。排保留本機的更新（81005 在第 1 位），沒有重讀，log 沒有其他錯誤行 | PASS |
| (8) 焦點與頂端列 | base：視窗失去焦點再取得焦點，點「首頁」，點「節目」再點「首頁」。log 沒有 `page update`、`page refresh`。第 4.0 秒以後沒有首頁的請求（沒有新的 `page=home ready`） | PASS |
| (9) review 項目 | 不是 qa 的項目 | 不適用 |
| (10) Netflix 實測 | 見下一節。`result=error` | FAIL |
| (11) 從不在「繼續觀看」的排播放 | base：從第 3 排（新上架）第 1 張播 81060 約 60 秒，`Esc` 回到詳細頁。`home progress local pos=58 watched=0 row=inserted`。81060 在第 1 位（比例 0.011，58/5400），原本的第 1 張在第 2 位。第 3 排的 81060 比例也是 0.011 | PASS |
| (12) 換集後回來 | base：播「繼續觀看」第 3 張的影集 81016 第 1 集，播放中按 `n` 換第 2 集（95016001），`Esc` 回來。`row=moved`，81016 在第 1 位。展開這張卡片：`第 1 季第 2 集：第 2 集：晨光`，`0 分鐘/48 分鐘`（`card open full ... episode=true`） | PASS |
| (13) 看完 | base：播 81060，點進度列的尾端（887 秒），播到結束。`home progress local pos=887 watched=1 row=inserted`。第 1 排第 1 張與第 3 排的 81060，比例都是 1.000 | PASS |
| (14) 之後的服務資料 | mod：(11) 的操作後 `result=modified`，「繼續觀看」換成假回應的排，81060 不在第 1 位。base：`result=unchanged`，本機的順序不變（81060 在第 1 位） | PASS |
| (15) 沒有「繼續觀看」排、播放失敗 | nocw：`row=none`，首頁仍是 10 排，沒有新增排。base 加 `start-fail`：log 沒有 `home progress local`，進度條和播放前相同 | PASS |

## Netflix 實測（(10) 與 (7)）

- 租約：lead 發放，2026-12-24 06:18～06:30。播放 1 次，用 `tools/nflease.py run`。
- 片子：《德魯納酒店》（81205849）。首頁按 下、下、右、右 到「請繼續觀賞」第 3 張，`Enter` 開詳細頁，再按播放。
- `play pick season=1 episode=1 id=81205851 resume=true`，`start_s=2798 (bookmark)`。播約 33 秒，`Esc`。
- `play end id=81205851 via=Esc license released ... release_ms=481`。沒有 E123。書籤：播前 2798 秒，播後 2829 秒。
- (7)：`[netflix] home progress local pos=2829 watched=0 row=moved`。首頁的進度條：播前 81205849 在第 3 位，比例 0.633。播後在第 1 位，比例 0.640（2829/4417）。原本的第 1 張移到第 2 位。判定 PASS。
- (10)：回來後有 1 行 `[netflix] page update event=exit-player result=error`，在 `play end` 後約 260 ms。只送 1 次，沒有重讀，畫面保留本機的更新（和 (6) 的規則相同）。判定 FAIL：服務的回應沒有用上，只能知道請求失敗。
- log 沒有錯誤原因。`update_page_exit` 的錯誤有 4 種來源：網路錯誤、HTTP 不是 200、回應解析失敗、換排時讀取片子資料失敗。測試報告寫明 `UpdatePage` 的欄位名稱是推測的。
- 因為 (10) 是 `error`，(7) g「之後服務的資料到了以服務為準」在實際資料沒有驗到。

## 其他

- (1) 的驗收條件寫「回來前後排的順序相同」。(7) 加入後，剛播的片子會移到第 1 位，所以順序不同。本報告用「沒有因為 `UpdatePage` 換排」判定。
- 假回應換的排沒有進度條：fake 的 `update_page` 只給片子，沒有書籤。這是假資料的限制，不影響判定。
- 截圖只存在 qa 的暫存目錄，沒有進 repo。
