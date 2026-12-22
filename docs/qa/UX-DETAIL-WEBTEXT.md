# qa 報告：UX-DETAIL-WEBTEXT（第 1 段）

- **Issue：** #426（PR #427）。
- **執行檔：** main `c747b9ab`（含 `d0a4052e`、`8dc9cf7b`、`56cf1e81`）。用 `git archive` 取出後 build，31836944 bytes，和 platform 的 DEF-DETAIL-RIGHTCOL-NF 報告相同。主 tree 與 `~/.local` 沒有 `c747b9ab` 的安裝版，所以用 qa 自己 build 的執行檔。
- **舊執行檔：** `4056bf07`（UX-TRAILER-LIST 合併），只用來比較 w2、w3、w4。
- **日期：** 2026-12-21
- **方式：** issue #426 的驗收 1、2。`browse --fake` 10 次。
- **執行環境：** 每次用新的暫時 `HOME` 與 4 個 `XDG_*`。開視窗的指令加主 tree 的 `tools/headless.sh`。設 `OMNIPLAY_NO_AUDIO=1` 與 `NFVIEW_UI_LAYOUT=1`。視窗 1280x720。假資料取自 `c747b9ab` 的 `tests/fixtures/browse`。只用假資料與公開測試內容，沒有送服務的請求。
- **開詳細頁：** 選設定檔，搜尋完整片名，按 `Enter`（`2:key=enter;4:key=slash;5:text=<片名>;7:key=enter;8:key=enter`）。
- **截圖：** 只在 qa scratchpad，判讀後刪除。
- **10 次的結束碼都是 0。** `panic`、`unknown action` 與 `script: bad` 都是 0 行。

| 次 | 片 | 操作 |
|---|---|---|
| w1 | 89201（電影，沒有進度） | 截圖 |
| w2 | 89202（電影，有進度） | 截圖。新舊各 1 次 |
| w3 | 89203（影集，看到第 1 季第 3 集，2 季） | 截圖，在播放鍵按 `Enter`，第 17 秒 `Esc`。新舊各 1 次 |
| w4 | 89204（影集，1 季，季名「範例影集」） | 截圖，點季名（930,463），截圖。新舊各 1 次 |
| w5 | 89204，假資料拿掉季的 `short_name` | 截圖 |
| w7 | 89203 | 點季選單（1007,463），截圖，點「第 2 季」（960,524），截圖 |
| h1 | 首頁 | 選設定檔後截圖，看主打區 |

## 結果：PASS

| 條件 | 結果 |
|---|---|
| 1. 沒有進度的電影 | PASS。w1：播放鍵是「播放」，`progress=-` |
| 1. 有進度的電影 | PASS。w2：播放鍵是「接續播放」，`progress=0.333:30 分鐘/90 分鐘`。新舊的截圖逐位元相同 |
| 1. 看到第 3 集的影集 | PASS。w3：播放鍵是「接續播放」，沒有季與集。舊執行檔是「接續播放 第 1 季第 3 集」 |
| 1. 影集的播放鍵播第 3 集 | PASS。w3：`play pick season=1 episode=3 id=89203103 resume=true`，`Enter` 後 `play request id=89203103 title=89203`。新舊的這 2 行相同 |
| 2. 2 季：下拉選單切換，2 秒內更新 | PASS。w7：選單有「第 1 季」「第 2 季」。`t=12.000` 點「第 2 季」，`t=12.041 season index=1 number=2`，`t=12.058 page=episodes ready ms=16 season=2 count=4`（58 ms）。截圖：選單顯示「第 2 季」，集清單是「第 1 集：細節 2-1」起 |
| 2. 1 季：右邊是季名，點了不開選單 | PASS。w4：`season=name`，右邊是「範例影集」。點季名前後的截圖逐位元相同 |
| 2. 拿掉季名欄位時顯示「第 1 季」 | PASS。w5：`season=name`，右邊是「第 1 季」 |

- w4 的播放鍵：新執行檔是「播放」，舊執行檔是「播放 第 1 季第 1 集」。`play pick season=1 episode=1 id=89204101 resume=false` 新舊相同。
- 舊執行檔在 w4 也是 `season=name`，也顯示「範例影集」。w4 的季名部分新舊相同，差別只在播放鍵。w5 沒有用舊執行檔跑。
- 主打區（REQ-UX-001）：h1 的截圖是「播放」與「更多資訊」，主打片是電影。
- w3 的第 3 集從假資料的進度位置開始，3.5 秒後播完，接著自動播第 4 集（`play next … pick=Episode(3)`、`play request id=89203104`）。這是假資料的進度接近片尾，和本任務無關。新舊執行檔相同。

## 其他

- 驗收 3（單元測試、build、test、clippy、regress、PR check）由 platform 驗證，見 `docs/test-reports/UX-DETAIL-WEBTEXT.md`（合計 1035 passed，failed 0）。
- Netflix 的季名在第 2 段（UX-DETAIL-WEBTEXT-NF）。季名的網頁觀察（`docs/qa/NF-OBS-SN143.md`）等使用者播完後申請租約。

## v0.7.0-rc.1 重測

- **版本：** v0.7.0-rc.1（`db917099`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `31af36fd17610953`）
- **判定：** PASS（第 1 段，假資料）
- **日期：** 2026-12-22 19:10
- **執行環境：** 和上方相同。假資料取自 `db917099` 的 `tests/fixtures/browse`。w5 的假資料同樣拿掉 89204 的 `short_name`。7 次的結束碼都是 0，`panic`、`unknown action`、`script: bad` 都是 0 行。
- **腳本：** 和上方的 w1～w5、w7、h1 相同。

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| 1. 播放鍵文字 | PASS | 截圖：w1「播放」，w2「接續播放」（`progress=0.333:30 分鐘/90 分鐘`），w3「接續播放」，w4、w5「播放」 |
| 1. 影集的播放鍵播第 3 集 | PASS | w3：`play pick season=1 episode=3 id=89203103 resume=true`，`play request id=89203103` |
| 2. 2 季切換 | PASS | w7：`t=12.000` 點「第 2 季」，`t=12.039 season index=1 number=2`，`t=12.056 page=episodes ready ms=17 season=2 count=4`（56 ms）。截圖的選單是「第 2 季」 |
| 2. 1 季的季名 | PASS | w4：`season=name`，右邊是「範例影集」。點季名前後的截圖逐位元相同 |
| 2. 沒有季名欄位 | PASS | w5：`season=name`，右邊是「第 1 季」 |
| 單元測試 | PASS | 引用 `docs/releases/v0.7.0-rc.1.log`：`button_text_and_play`、`season_menu_and_episodes`、`season_name_from_data` 都是 ok。lib `1024 passed; 0 failed; 4 ignored`，其他 24 passed |

- 7 次的 log 事件和 main（`c747b9ab`）相同。差別只有 w7 的 `ms=17`（main 是 16）。
- 其他驗收引用 main 的結果（本報告上方）。
