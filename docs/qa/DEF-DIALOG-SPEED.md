# qa 報告：DEF-DIALOG-SPEED

- **Issue：** #397（PR #398、Redo PR #399）
- **合併 commit（第 1 次）：** `4cbe0f89`（0.6.0）。執行檔：用 `git archive` 取出後 build，31374680 bytes，和 platform 的報告相同。
- **日期：** 2026-12-20
- **方式：** REQ-UX-004「展開的速度」(a)～(e)、點選門檻（`t` 0.97 不開、≥ 0.98 開）、開始展開後約 50 ms 的截圖。
- **執行環境：** 每次用新的暫時 `HOME` 與 5 個 `XDG_*`。開視窗的指令加主 tree 的 `tools/headless.sh`，視窗 1280x720。設 `OMNIPLAY_NO_AUDIO=1` 與 `NFVIEW_UI_LAYOUT=1`。假資料取自 `4cbe0f89`（`tests/fixtures/browse`）。只用假資料，沒有送服務的請求。
- **卡片：** 第 1 排第 2 張（`row=0 col=1`），滑鼠在海報中央 `398,550`。海報寬 227.4，1.3 倍是 295.6。

## Redo（PR #399）：PASS

- **合併 commit：** `763c8abc`。執行檔：用 `git archive` 取出後 build，31373888 bytes，和 platform 的報告相同。
- **方式：** 第 1 次的 4 個點選腳本（共 24 次點選）與 (a)～(e) 的腳本，用新執行檔重跑。假資料取自 `763c8abc`。
- **修改：** 點選改用放開那格的 `t` 判定（`docs/design/DEF-CARD-HOVER-JANK.md`）。

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| 點選門檻：放開時 `t` < 0.98 不開 | PASS | 放開在 0.928、0.963：`card click eaten ... grow=0.93`、`grow=0.96`，沒有開詳細頁 |
| 點選門檻：放開時 `t` ≥ 0.98 開 | PASS | 放開在 0.984～1.000 的 22 次，都是 `page=details open id=81145` |
| 沒有反應的點選 | PASS | 0 次。24 次都有 1 行結果 |
| (a)～(e) 抽 1 次 | PASS | 1.3 倍：`ms=99.8` 時 `w=326.8`。完全展開 200.1 ms。`t` 與 `alpha` 單調，`|alpha − t|` 最大 0.000。增加量的相鄰比最大 0.837。最大間隔 16.9 ms。收回 207.6 ms 完成，`t` 不增加，相鄰比最大 0.885 |
| log | PASS | 5 次執行的結束碼都是 0，`panic` 0 行，`unknown action` 0 行 |

| `tap`（開始後） | 按下的 `t` | 放開的 `t` | 結果 | 次數 |
|---|---|---|---|---|
| 67 ms | 0.875 | 0.928 | `card click eaten grow=0.93` | 1 |
| 84 ms | 0.928 | 0.963 | `card click eaten grow=0.96` | 1 |
| 99～100 ms | 0.963 | 0.984～0.985 | `page=details open`（149～150 ms） | 3 |
| 116～117 ms | 0.984～0.985 | 0.995 | `page=details open`（166～167 ms） | 7 |
| 133～134 ms | 0.995 | 0.999 | `page=details open`（183～184 ms） | 6 |
| 150 ms | 0.999 | 1.000 | `page=details open`（200～201 ms） | 4 |
| 167～200 ms | 1.000 | 1.000 | `page=details open` | 2 |

- 第 1 次沒有反應的情況（按下 0.963～0.985，放開 0.984～0.995）：這次 10 次都開了詳細頁。
- 這次的畫面時間和第 1 次不同，沒有放開在 0.975、0.991 的點選。
- 50 ms 截圖這次沒有重做（lead 的指示只有點選門檻表與 (a)～(e)）。

## 第 1 次（PR #398，`4cbe0f89`）：FAIL（點選門檻的「≥ 0.98 時開」）

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| (a) 100 ms 內到 1.3 倍 | PASS | 8 次。`ms` ≤ 100 的最後 1 行：`w` 318.5～326.9（`ms` 83.3～100.0） |
| (b) 250 ms 內完全展開 | PASS | 8 次都在 200.0～200.7 ms（`w` 341.1，`alpha` 1.000） |
| (c) 單調、`alpha` 等於 `t`、先快後慢 | PASS | 8 次。`t` 與 `alpha` 都不減少，`|alpha − t|` 最大 0.000。`w` 每 ms 的增加量從 1.563～1.572 減到 0.006，相鄰比最大 0.838（≤ 1.10） |
| (d) 展開的相鄰間隔 ≤ 25 ms | PASS | 8 次的最大間隔 16.8～17.2 ms |
| (e) 收回 | PASS | 8 次。`ms` 從 0.0 開始，`t` 與 `alpha` 不增加，最後 1 行 `ms` 200.2～200.9（≤ 250），`t` 0.000。減少量的相鄰比最大 0.833 |
| 點選門檻：0.97 時不開 | PASS | 點選在 `t` 0.93、0.96 時：`card click eaten ... grow=0.93`、`grow=0.96`，4 次都沒有開詳細頁 |
| 點選門檻：≥ 0.98 時開 | **FAIL** | 放開在 `t` 0.984～0.995 的 12 次，都沒有開詳細頁，也沒有 `card click eaten`。按下在完全展開的下 1 格以後（`t` ≥ 0.994）才開 |
| 50 ms 截圖 | PASS | 截圖的卡片寬 293 px，是 `ms=50.0` 的那格（`w=293.2`，`alpha=0.579`，在 0.3～0.8）。播放、加入清單、展開鍵與「影集」字樣都是半透明 |
| log | PASS | 6 次執行的結束碼都是 0，`panic` 0 行，`unknown action` 0 行 |

### 點選門檻的資料

- 腳本：滑鼠停在卡片上，在不同時間送 `tap=398,550`。`tap` 在送出後的 3 格送出事件：第 1 格移動，第 2 格按下，第 3 格放開。
- 下表的「按下」「放開」是那 2 格的 `t`（`[ui] card grow` 行）。`card open full` 在 `t` 0.981～0.985 的那格（開始後約 150 ms）。
- 4 次執行，共 24 次點選。

| `tap`（開始後） | 按下的 `t` | 放開的 `t` | 結果 | 次數 |
|---|---|---|---|---|
| 66～67 ms | 0.875 | 0.928 | `card click eaten grow=0.93` | 2 |
| 83～84 ms | 0.928 | 0.963 | `card click eaten grow=0.96` | 2 |
| 100～102 ms | 0.963～0.968 | 0.984～0.985 | 沒有反應 | 3 |
| 109 ms | 0.975 | 0.991 | 沒有反應 | 1 |
| 115～117 ms | 0.982 | 0.994 | 沒有反應 | 3 |
| 116～118 ms | 0.984～0.985 | 0.995 | 沒有反應 | 5 |
| 130～133 ms | 0.994～0.995 | 0.999 | `page=details open`（181～184 ms） | 4 |
| 150～200 ms | 0.999～1.000 | 0.999～1.000 | `page=details open` | 4 |

- 「沒有反應」的 12 次：沒有 `card click eaten`、`card close via=click`、`page=details open`。卡片照常完全展開。
- 按下在完全展開的那格或之前，放開在那格或之後：點選沒有反應。按下在完全展開的下 1 格以後，才開詳細頁。
- 結果：開始後約 130～150 ms 內按下的點選，不開詳細頁，也不算吃掉。使用者要再點 1 次。
- 原因 **[不確定]**：完全展開的那格才啟用卡片的按鈕。按下的那格，卡片還不接受點選。

## 其他

- 開始延遲 `wait_ms` 是 400～416 ms。`card open full` 的 `ms=` 是 547～566，`t` 0.981～0.985。
- 截圖只在 qa scratchpad，判讀後刪除。
- 單元測試引用 `docs/test-reports/DEF-DIALOG-SPEED.md`：`card_grow_curve`、`card_closes_with_the_curve`、`card_reopens_from_its_size` 等都是 ok，lib 909 passed。

## 原始資料

- qa scratchpad 的 `ds/`、`ds2/`（Redo）的 `run.sh`、`cg.py`、`clk2.py` 與各次的 log（本機，沒有 commit）。

## v0.6.0-rc.1 重測

- **版本：** v0.6.0-rc.1（`ac350aa67`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `cfbbd0cc7c7c384a`）
- **判定：** PASS（不用帳號的範圍）
- **日期：** 2026-12-21 10:32～10:34
- **執行環境：** 每次用新的暫時 `HOME` 與 5 個 `XDG_*`。主 tree 的 `tools/headless.sh`，視窗 1280x720。設 `OMNIPLAY_NO_AUDIO=1`、`NFVIEW_UI_LAYOUT=1`。假資料是 `ac350aa67` 的 `tests/fixtures/browse`（沒有改）。負載：load average 27～41（其他 qa 助手同時在跑）。
- **卡片：** 第 1 排第 2 張（`row=0 col=1`，81145），滑鼠在 `398,550`。
- **腳本：** ds1：`1:key=enter;3:hover=398,550;6:hover=640,150;8:key=q`（展開與收回）。ds2、ds3、ds3b：3 秒 hover 後在 3.467 或 3.517 送 `tap=398,550`。

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| (a) 100 ms 內到 1.3 倍（295.6） | PASS | ds1：`ms=100.0` 時 `w=326.9`（`t=0.875`） |
| (b) 250 ms 內完全展開 | PASS | ds1：`ms=200.0` 時 `t=1.000`、`w=341.1`、`alpha=1.000` |
| (c) 單調、`alpha` 等於 `t`、先快後慢 | PASS | ds1 展開 13 行：`t` 與 `alpha` 不減少，`|alpha − t|` 最大 0.000，增加量的相鄰比最大 0.833 |
| (d) 相鄰間隔 ≤ 25 ms | PASS | ds1 展開的最大間隔 17.2 ms |
| (e) 收回 | PASS | ds1：`t=6.011 card close ... via=leave`。收回 13 行，`ms` 0.0 到 200.1，`t` 1.0 到 0.0，不增加，`|alpha − t|` 最大 0.000，最大間隔 16.8 ms，相鄰比最大 0.831 |
| 點選門檻：放開時 `t` < 0.98 不開 | PASS | ds2：`card click eaten row=0 col=1 id=81145 at=398,550 grow=0.88`。ds3b：`card click eaten ... grow=0.96`。2 次都沒有開詳細頁、沒有播放 |
| 點選門檻：放開時 `t` ≥ 0.98 開 | PASS | ds3：放開那格是 `card open full ... t=0.984`，同 1 格 `card picture id=81145`、`play direct load id=81145 kind=show`。rc 的圖片點選是直接播放（DEF-PLAY-OPENS-DETAIL），main 報告的 `page=details open` 改成這個動作 |
| 沒有反應的點選 | PASS | 3 次點選都有 1 行結果（`card click eaten` 或 `card picture`） |
| 50 ms 截圖 | 引用 main | main 報告 PASS，這次沒有重做 |
| 單元測試 | PASS | 引用 rc 的 `cargo test`（`docs/releases/v0.6.0-rc.1.log`）：`browse_home::tests::card_grow_curve ... ok`、`card_closes_with_the_curve ... ok`、`card_reopens_from_its_size ... ok`。lib `925 passed; 0 failed; 4 ignored` |
| log | PASS | ds1、ds2、ds3b 的結束碼是 0。ds3 是 124（見下面）。4 次的 `panic` 0 行，`unknown action` 0 行 |

- ds3 的結束碼 124 是腳本的問題：點選開始播放後，6 秒的 `key=q` 只結束播放（`play end id=95145000 via=Q license released`），選片畫面留著，90 秒的 `timeout` 結束它。ds3b 改成先 `Esc` 再 `Q`，結束碼 0。
- `card open full` 的 `ms=` 是 566～588，`wait_ms` 416～420。
