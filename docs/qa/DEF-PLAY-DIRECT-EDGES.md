# qa 報告：DEF-PLAY-DIRECT-EDGES

- **Issue：** #404（PR #405）
- **合併 commit：** `67bebde0`（0.6.0）。執行檔：用 `git archive` 取出後 build，31407384 bytes，和 platform 的報告相同。
- **日期：** 2026-12-20
- **方式：** issue #404 的驗收 N1～N3。`browse --fake` 10 次。
- **執行環境：** 每次用新的暫時 `HOME` 與 5 個 `XDG_*`。開視窗的指令加主 tree 的 `tools/headless.sh`，視窗 1280x720。設 `OMNIPLAY_NO_AUDIO=1` 與 `NFVIEW_UI_LAYOUT=1`。假資料取自 `67bebde0`：N1 用 `tests/fixtures/browse-noep`（89601 第 1 季 0 集，89602 沒有季，89603 電影），N2、N3 用 `tests/fixtures/browse`。只用假資料與公開測試內容，沒有送服務的請求。
- **截圖：** 只在 qa scratchpad，判讀後刪除。

## 結果：PASS

### N1：沒有可以播的集

| 次 | 入口 | log（摘要） | 結果 |
|---|---|---|---|
| a1 | 主打區「播放」（`↑` 再 `Enter`），89601 | `loading show kind=play t=3.000` → `episodes ready ... count=0` → `loading hide reason=error t=3.020` → `dropped id=89601: no episode to play` → `page=details open id=89601 (direct play failed)` | PASS。`play request` 0 行。`Esc` 回首頁（`page=home back top=0`） |
| a2 | 卡片 ▶（`Tab` 再 `Enter`），89601 | `card focus ... button=play` → `card play` → `count=0` → `loading hide reason=error t=4.024` → `page=details open id=89601 (direct play failed)` | PASS。`play request` 0 行 |
| b1 | 卡片 ▶（`tap`），89602 | `card play` → `seasons count=0` → `loading hide reason=error t=4.048` → `page=details open id=89602 (direct play failed)` | PASS。截圖：詳細頁，「0 季」，選集區是「沒有可以播放的集數」。`Esc` 回首頁 |
| b2 | 卡片的圖（`tap`），89602 | `card picture` → `seasons count=0` → `loading hide reason=error` → `page=details open id=89602 (direct play failed)` | PASS。`play request` 0 行 |
| c1 | 卡片 ▶（`Tab` 再 `Enter`），89603（電影，對照） | `play request id=89603 title=89603 direct=true`，`license request` 1 次 | PASS。`Esc` 後 `license released`、`page=home back from play` |

- 4 次的失敗都在讀取完成的同 1 格（約 15～20 ms）收起載入畫面，沒有停在載入畫面。

### N3：開始失敗的通知

| 次 | 入口（`start-fail`） | log | 截圖 |
|---|---|---|---|
| n3a | 第 0 排第 1 張的 ▶（`tap`） | `loading hide reason=error t=5.596`，`layout notice rect=496,652,287,40`，`page=home back from play id=81145 top=0` | 卡片（`card=227,362,341,358`）仍展開，和通知重疊的部分由通知蓋在上面 |
| n3b | 第 0 排第 0 張的 ▶（`Tab` 再 `Enter`） | `loading hide reason=error t=5.840`，`layout notice` 同上 | 卡片（`card=48,362,341,358`）仍展開 |
| n3c | 主打區「播放」 | `loading hide reason=error t=4.021`，`layout notice` 同上，`page=home back from play id=81005 top=0` | 沒有展開的卡片 |
| n3d | 卡片 ▶，`start-delay=3`，讀取中按 `Esc` | `loading hide reason=cancel t=5.514`，`play direct cancel` | 沒有通知（取消不是失敗） |

- 像素檢查：通知矩形內縮 3 px（281×34，9554 個像素）。3 次都全部是灰階（色差 0），亮度最小 45（通知的底色）。比 45 暗的像素 0 個，所以通知的文字範圍內沒有卡片的像素（卡片底色是 24）。
- n3a 截圖中，通知完整顯示「無法播放：測試注入的啟動失敗。」，卡片沒有收起。

### N2：詳細頁上方圖片區的按鈕

| 次 | 操作 | log | 結果 |
|---|---|---|---|
| n2 | 用資訊區開詳細頁，點「加入我的清單」（`531,276`） | `mylist details ... button=busy`，之後 `button=remove` | PASS。我的清單照常切換，`play request` 0 行 |
| n2 | 再點「關閉 Esc」（`1086,120`） | `page=home back top=0` | PASS。關閉詳細頁，`play request` 0 行 |

- 單元測試 `buttons_on_picture_do_not_play` 引用 platform 的報告（ok）。

### log

- 10 次的結束碼都是 0，`panic` 0 行，`unknown action` 0 行。
- 有播放的 c1：`license request` 1 次，`license released` 1 次。

## 其他

- N1 的 4 次，入口是卡片時 log 也寫 `billboard play dropped`（DEF-PLAY-OPENS-DETAIL 的 qa 報告也記了這點）。動作正確，只是字樣和入口不同。
- PR 請 qa 在 Netflix 確認開始失敗的通知也在卡片上方。帳號實測不能截圖，這次也沒有會失敗的卡片可以用，所以沒有做。Netflix 上只能確認 `layout notice` 的行與失敗流程，要做時請 lead 安排。

## 原始資料

- qa scratchpad 的 `pe/run.sh` 與各次的 log（本機，沒有 commit）。

## v0.6.0-rc.1 重測

- **版本：** v0.6.0-rc.1（`ac350aa67`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `cfbbd0cc7c7c384a`）
- **判定：** PASS（不用帳號的範圍）
- **日期：** 2026-12-21 10:35～10:36
- **執行環境：** 每次用新的暫時 `HOME` 與 5 個 `XDG_*`。主 tree 的 `tools/headless.sh`，視窗 1280x720。設 `OMNIPLAY_NO_AUDIO=1`、`NFVIEW_UI_LAYOUT=1`。假資料取自 `ac350aa67`：N1 用 `tests/fixtures/browse-noep`，N3 用 `tests/fixtures/browse`。負載：load average 27～41（其他 qa 助手同時在跑）。
- **腳本：** a1：`2:key=up;3:key=enter;5:shot;6:key=escape;7:key=q`。n3a：`1:key=enter;2:start-fail;3:hover=398,550;4.5:tap=260,589;7:hover=398,550;8:shot;9:key=q`。

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| N1：主打區「播放」，89601（季有 0 集） | PASS | a1：`loading show kind=play t=3.006` → `seasons count=1` → `loading hide reason=error t=3.039` → `page=episodes ready ... count=0` → `billboard play dropped id=89601: no episode to play` → `page=details open id=89601 (direct play failed)`。`play request` 0 行。5.037 的截圖：詳細頁，「1 季」，選集區是「沒有可以播放的集數」。`Esc`：`page=home back top=0` |
| N1：其他入口（a2、b1、b2、c1） | 引用 main | main 報告都是 PASS，這次沒有重做 |
| N3：開始失敗的通知在展開的卡片上方 | PASS | n3a：`card play id=81145` → `play request ... direct=true` → `loading hide reason=error t=5.588`、`play error id=95145000 (測試注入的啟動失敗。)`、`layout notice rect=496,652,287,40 text=無法播放：測試注入的啟動失敗。`、`page=home back from play id=81145 top=0` |
| N3：像素檢查 | PASS | 8.039 的截圖。通知矩形內縮 3 px（281x34，9554 像素）：色差 0，亮度最小 45，比 45 暗的像素 0 個（卡片底色 24 沒有畫在通知上）。卡片仍展開（底色 `(24,24,24)` 48709 像素，外框 227,554～567,719） |
| N3：n3b、n3c、n3d | 引用 main | main 報告都是 PASS，這次沒有重做 |
| N2：詳細頁上方圖片區的按鈕 | 引用 main | main 報告 PASS |
| 單元測試 | PASS | 引用 rc 的 `cargo test`（`docs/releases/v0.6.0-rc.1.log`）：`browse_details::tests::direct_play_no_episode ... ok`、`no_episodes_on_page ... ok`、`buttons_on_picture_do_not_play ... ok` |
| log | PASS | 2 次的結束碼都是 0，`panic` 0 行，`unknown action` 0 行。n3a 的 `license request` 0 行 |

- 截圖判讀後已刪除。
