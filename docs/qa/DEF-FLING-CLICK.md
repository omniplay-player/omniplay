# qa 報告：DEF-FLING-CLICK

- **Issue：** #434（PR #437）
- **合併 commit：** `506c0495`（0.8.0）
- **執行檔：** 新版是 main `506c0495`，用 `git archive` 取出後 build，31974072 bytes。platform 的是 31974056 bytes。差 16 bytes 的原因：取出的原始碼沒有 `.git`，版本字串不同。舊版是前次合併 `53397454`（同樣方式 build）。
- **日期：** 2026-12-22
- **方式：** issue #434 的驗收 1～3。`browse --fake` 新舊各 7 次，視窗 1280x720。開頭 `2:key=enter` 選設定檔。
- **執行環境：** 每次用新的暫時 `HOME` 與 4 個 `XDG_*`。開視窗的指令加主 tree 的 `tools/headless.sh`。設 `OMNIPLAY_NO_AUDIO=1` 與 `NFVIEW_UI_LAYOUT=1`。假資料取自 `506c0495` 的 `tests/fixtures/browse`。只用假資料，沒有送服務的請求。
- **14 次的結束碼都是 0。** `panic`、`unknown action` 與 `script: bad` 都是 0 行。

## 結果：PASS

| 次 | 操作 | 舊版 `53397454` | 新版 `506c0495` |
|---|---|---|---|
| ge | 滾輪 1 格，0.1 秒後點第 1 排的卡片（`tap=400,540`） | `fling stop`，沒有開詳細頁 | `t=6.184 fling stop src=wheel`，`t=6.201 page=details open id=81145 kind=show`，`ready ms=16` |
| gn | 滾輪 1 格，0.1 秒後在卡片上按下，移動 4 px 放開 | `fling stop`，沒有開詳細頁 | `fling stop src=wheel`，`t=6.288 page=details open id=81145` |
| gm | 滾輪 1 格，0.1 秒後在卡片上按下，移動 40 px 放開 | `fling stop`，`drag end` | `fling stop src=wheel`，`drag end page pos=59.6 v=400 src=drag`，沒有開詳細頁 |
| fd | 往上拖曳 250 px 放開，0.25 秒後點一下 | `fling stop`，沒有開詳細頁 | `drag end … src=drag`，`fling stop src=drag`，沒有開詳細頁 |
| fw | 往上拖曳 250 px，慣性中轉滾輪 1 格，再點一下 | `fling stop`，沒有開詳細頁 | `fling v=1092 src=wheel`，`fling stop src=drag`，沒有開詳細頁 |

- fd、fw 的 `card open start` 是游標停留時卡片放大，不是開詳細頁。

| 驗收條件 | log 或步驟 | 結果 |
|---|---|---|
| 1. 首頁：滾輪慣性中點卡片開詳細頁 | ge、gn | PASS |
| 1. 移動超過 6 px 照拖曳 | gm | PASS |
| 1. 拖曳慣性中點一下只停止 | fd | PASS |
| 1. 拖曳慣性中轉滾輪再點一下只停止 | fw | PASS |
| 1. 詳細頁：滾輪慣性中點卡片或按鈕 | 引用 `docs/test-reports/.merge-PR-437.log`：`fling_click_wheel_details`、`fling_click_wheel_episode_after_align` 都是 ok | PASS |
| 1. 觸控板的慣性 | 引用 `.merge-PR-437.log`：`touchpad` ok | PASS |
| 1. 單元測試 | `.merge-PR-437.log`：`fling_click_wheel_opens_card`、`fling_click_drag_only_stops`、`fling_origin`、`flick_fast_drag_flings_and_press_stops` 都是 ok。合計 `1074 passed; 0 failed`，另一組 `27 passed` | PASS |
| 2. REQ-UX-069 既有的驗收 | `wheel_inertia_stops` ok。platform 的 regress `summary pass=16 diff=0` | PASS |
| 3. 不新增服務請求 | 14 次都只有假目錄 | PASS |

## 其他

- 最早的 8 次沒有選設定檔，畫面停在設定檔選單，不列入。
- 第 1 輪用 platform 的座標 `tap=400,650`。這個位置在第 1 排與第 2 排之間（第 2 排的標題），新舊版都沒有開詳細頁。這不是缺陷。改點 `400,540`（第 1 排的卡片）後，結果如上表。
- 沒有用實體滑鼠或觸控板測。詳細頁與觸控板只引用單元測試。

## v0.8.0-rc.1 重測

- **版本：** v0.8.0-rc.1（`9c0ecc6a`）
- **執行檔：** `~/.local/bin/omniplay-rc`（32008832 bytes，sha256 開頭 `e2048f3e18e79532`，`--version` 印 `omniplay 0.1.0 (9c0ecc6a)`）
- **判定：** PASS
- **日期：** 2026-12-22 21:29
- **執行環境：** 和上方相同。假資料取自 `9c0ecc6a`，和 main 實測用的相同。
- **腳本：** 和上方的 ge、gn、gm、fd、fw 相同（時間取自 main 的 log 的 `script` 行）。5 次的結束碼都是 0，`panic`、`unknown action`、`script: bad` 都是 0 行。

| 次 | rc.1 | main `506c0495` | 結果 |
|---|---|---|---|
| ge | `fling stop src=wheel`，`page=details open id=81145` | 相同 | 開詳細頁 |
| gn | `fling stop src=wheel`，`page=details open id=81145` | 相同 | 開詳細頁 |
| gm | `fling stop src=wheel`，`drag end page pos=59.5 v=400 src=drag` | `pos=59.6`，其他相同 | 照拖曳，沒有開詳細頁 |
| fd | `drag end page pos=250.0 v=1667 src=drag`，`fling stop src=drag` | `v=1875`，其他相同 | 只停止，沒有開詳細頁 |
| fw | `drag end … v=2083 src=drag`，`fling v=1771 src=wheel`，`fling stop src=drag` | `v=1250`、`v=1092`，其他相同 | 只停止，沒有開詳細頁 |

- fd、fw 的速度不同。拖曳是腳本送的移動事件，速度依事件的實際間隔計算，每次執行都不同。結果相同。
- gm、fd、fw 的 `page=details open` 都是 0 行。
