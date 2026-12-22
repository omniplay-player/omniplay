# qa 報告：UX-TRAILER-DSN

- **Issue：** #439（PR #442）
- **合併 commit：** `f66d7389`（0.8.0）
- **執行檔：**
  - 假資料：main `f66d7389` 用 `git archive` 取出後 build，31994744 bytes。platform 的是 31994720 bytes，差 24 bytes 的原因是取出的原始碼沒有 `.git`。
  - Disney+ 帳號：main `a25d367d`（包含本任務與 DEF-LEASE-SVC-GUARD），32008856 bytes。
- **日期：** 2026-12-22
- **方式：** REQ-UX-086 驗收 (1)～(5)。
  - (2) 用 `browse --fake` 3 次。
  - (5) 用 Disney+ 租約（20:19～20:40，lead 發）。執行 `nflease.py run --service disney`，所以程式會擋下 Netflix 的播放。
  - 每個 `Enter` 前，腳本先確認 log 的頁面與焦點，不符合就停止。
- **執行環境：** 假資料每次用新的暫時 `HOME` 與 4 個 `XDG_*`。開視窗的指令加主 tree 的 `tools/headless.sh`。設 `OMNIPLAY_NO_AUDIO=1` 與 `NFVIEW_UI_LAYOUT=1`。帳號實測的畫面不截圖。

## 結果：PASS

| 條件 | log 或截圖 | 結果 |
|---|---|---|
| (1)、(3) 單元測試 | 引用 `docs/test-reports/.merge-PR-442.log`：`detail_more_trailer_action`、`detail_more_without_trailer`、`detail_more_page_not_kept_sends_nothing`、`action_types_names_only`、`trailer_playback_requests`、`trailer_ad_plan_and_clear_refused`、`disney_errors_for_the_user`、`trailer_image_keys` 都是 ok。合計 `1082 passed; 0 failed`，另一組 `28 passed` | PASS |
| (2) 有預告的假片（9101） | `detail trailer=yes`，`section=yes item=214,775,242,165`。截圖：捲動後有「預告及更多資訊」區塊，1 個項目「預告」 | PASS |
| (2) 沒有預告的假片（9102） | `detail trailer=no`。截圖：集清單下面沒有區塊，沒有空位 | PASS |
| (2) 上方按鈕列 | 2 部的截圖都只有「播放」，沒有預告鍵。`buttons=play:230,523,124,40` | PASS |
| (2) 請求 | 開詳細頁只有 `[fake] detailmodal` 與 `[fake] similars` | PASS |
| (2) 假資料播預告 | `Tab` 1 次到 `details focus=trailer`，`Enter`：`trailer start`，`[trailer] encrypted`，`path=cdm scheme=cenc`。`Esc`：`play end id=trailer via=Esc license released`，`page=details back from trailer … focus=trailer` | PASS |
| (4) 解碼路徑 | 假資料與帳號的預告都是 `[video] path=cdm scheme=cenc` | PASS |
| (5) 帳號：有沒有 `trailer` 動作 | 見下方。`[disney] page actions types=playback,trailer,modifySaves,download,share` | PASS |
| (5) 帳號：播預告 | 見下方 | PASS |
| (5) 帳號：接著播正片，沒有名額已滿的錯誤 | 見下方 | PASS |

## 驗收 (5)：Disney+ 帳號實測

片：「動物方城市」（電影，`ee6e9e33`）。用搜尋開詳細頁。Netflix 的搜尋沒有結果。omniplay 用的設定檔沒有這部片的書籤（`progress=-`）。

| 時間（t） | log |
|---|---|
| 13.000 | `page=details open id=entity-ee6e9e33… kind=movie`。`[disney] page actions types=playback,trailer,modifySaves,download,share` |
| 13.339 | `detail trailer=yes`。區塊的項目在 `item=214,811,242,165` |
| 17.003 | `Tab`：`details focus=trailer` |
| 18.500 | `Enter`：`trailer start`，`play service=disney id=trailer`，`[disney] playback kind=trailer` |
| — | `[engine] trailer: video 6 fragments, audio 2 tracks …, duration 42.751s`。`[trailer] encrypted` |
| 20.349 | `license request id=trailer`（1 次）。`[video] path=cdm scheme=cenc segment=1 1280x720` |
| 43.505 | `Esc`：`play end id=trailer via=Esc license released release_ms=4`。`trailer end reason=back`。`page=details back from trailer … focus=trailer` |
| — | `cdm: nonmono=0 decode_errors=0`。預告播放期間沒有 `[events]` 與 `[disney] progress … sent` 的行 |

- `page actions types=` 只有 type 名稱，沒有 id。`v1.10` 的回應有 `trailer` 動作，REQ-UX-086 (4) 的不確定點解除。
- 上方按鈕列只有播放鍵。`Tab` 的順序是播放鍵、預告項目，再回播放鍵。

接著播正片：

- 同一次執行中，焦點回到播放鍵，`Enter`。`[disney] playback kind=main`。約 8 秒後停止：
  - `play engine start failed … (這部片的分段格式不支援（30 個 EXT-X-MAP，上限 16），已停止播放。)`
  - 畫面的訊息是「無法開始下載影片。請檢查網路後重新播放。」。
  - 這部片的串流有 30 個 `EXT-X-MAP`。停在 license 之前，沒有送 license，沒有名額的錯誤。和本任務無關。
- 300 秒後另開 1 次 `play`，播影集 `deffbf55`（omniplay 首頁 row 1，進度 0.4%）35 秒：
  - `[disney] playback kind=main`，`license 674 bytes`，`path=cdm scheme=cenc`。
  - `frames: shown=811 dropped=0 (0.00%) span=34.29s`。`license released`。
  - 沒有名額已滿的錯誤。
  - 播完的 `userstate`：`progressPercentage=3 secondsRemaining=4031`。這部片的書籤從 0.4% 變成 3%。

## 其他

- 觀察，不在本任務的驗收：
  - 「動物方城市」的正片不能播，原因是 `EXT-X-MAP` 超過上限 16。畫面卻顯示「請檢查網路」。訊息和實際原因不同，使用者會以為是網路問題。
  - 1280x720 時，預告區塊在 y 775～811，開詳細頁時要捲動才看得到（HERO 的版面）。platform 的報告也有記。
- 假資料的 dp 第 1 次多按 1 次 `Tab`，焦點到播放鍵，播了假資料的正片。改成 1 次後結果如上表。
- 租約已歸還。

## v0.8.0-rc.1 重測

- **版本：** v0.8.0-rc.1（`9c0ecc6a`）
- **執行檔：** `~/.local/bin/omniplay-rc`（32008832 bytes，sha256 開頭 `e2048f3e18e79532`，`--version` 印 `omniplay 0.1.0 (9c0ecc6a)`）
- **日期：** 2026-12-23 07:39～07:41。Disney+ 租約 DSN-PROGRESS-READ（lead 發），和 DSN-PROGRESS-READ 的實測同一次租約。
- **判定：** PASS（Disney+ 帳號）。假資料的部分在 2026-12-22 的 rc.1 第 3 節已做。

片：「動物方城市」（`ee6e9e33`），和上方的帳號實測相同。用搜尋開詳細頁，Netflix 的搜尋沒有結果。

| 時間（t） | log |
|---|---|
| 11.001 | `focus page=search service=disney row=0 col=0` |
| 17.000 | `page=details open id=entity-ee6e9e33… kind=movie`。`[disney] page actions types=playback,trailer,modifySaves,download,share` |
| 17.284 | `detail trailer=yes` |
| 22.006 | `Tab`：`details focus=trailer` |
| 24.000 | `Enter`：`trailer start`，`play service=disney id=trailer`，`[disney] playback kind=trailer` |
| — | `[engine] trailer: video 6 fragments, audio 2 tracks …, duration 42.751s`。`[trailer] encrypted` |
| 25.465 | `license request id=trailer`（1 次）。`[video] path=cdm scheme=cenc segment=1 1280x720` |
| 50.011 | `Esc`：`play end id=trailer via=Esc license released release_ms=10`。`trailer end reason=back`。`page=details back from trailer … focus=trailer` |

- `frames: shown=528 dropped=0 (0.00%) span=22.50s`。`cdm: nonmono=0 decode_errors=0`。
- 預告播放期間沒有 `[events]` 的行，沒有 `[disney] progress … sent` 的行。
- 按 `Enter` 前，腳本確認焦點是 `details focus=trailer`。
- 租約已在 07:40 歸還。
