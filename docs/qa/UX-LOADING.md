# qa 報告：UX-LOADING

- **Issue：** #400（PR #401）
- **合併 commit：** `f317502e`（0.6.0）。執行檔：用 `git archive` 取出後 build，31389968 bytes，和 platform 的報告相同。
- **日期：** 2026-12-20
- **方式：** REQ-UX-070 驗收 (1)～(6) 用 `browse --fake`，(8) 用 Netflix 帳號。(7) 等網頁版的觀察，這次不做。
- **執行環境（(1)～(6)）：** 每次用新的暫時 `HOME` 與 5 個 `XDG_*`。開視窗的指令加主 tree 的 `tools/headless.sh`，視窗 1280x720。設 `OMNIPLAY_NO_AUDIO=1` 與 `NFVIEW_UI_LAYOUT=1`。假資料取自 `f317502e`（`tests/fixtures/browse`）。只用假資料與公開測試內容，沒有送服務的請求。
- **腳本：** 每次先開「接力測試影集」的詳細頁：`2:key=enter;4:key=slash;5:text=接力;7:key=enter;8:key=enter`。
- **截圖的量法：** 「非底色」是任一色版 > 8 的像素。「色差」是非底色像素中，最大色版減最小色版的最大值。截圖只在 qa scratchpad。

| 執行 | 腳本（開詳細頁之後） |
|---|---|
| r1 | `10:start-delay=3;10.5:key=enter;10.6:shot;11:shot;12.5:shot;17:shot` |
| r3 | `10:start-delay=3;10.5:key=enter;11.5:key=escape;12.5:shot;13:key=enter` |
| r3b | `10:start-delay=3;10.5:key=enter;13.2:key=escape;14:shot;14.2:key=enter;14.25:key=escape;15:key=enter` |
| r4 | `10:start-fail;10.5:key=enter;11.5:shot;13:key=escape;14:shot` |
| r5 | `9:fullscreen=on;10:start-delay=3;10.5:key=enter;11.5:shot;17:shot` |
| r6f | `10:key=enter;13:key=f;17:start-delay=3;18:key=n;18.1:shot;19:shot;20:shot;26:shot` |
| r6w | 同 r6f，沒有 `13:key=f` |

## 結果：PASS

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| (1) 100 ms 內顯示 | PASS | r1：`t=10.500 script key=enter` 與 `loading show kind=play t=10.500` 在同 1 格（0 ms）。r3、r3b、r4、r5 也都是 0～1 ms |
| (1) 載入畫面的內容 | PASS | r1 的 3 張（10.6、11、12.5）：1280×720，非底色 722 像素，範圍 612,332..667,387（56×56 以內），色差 0，最亮 255。沒有詳細頁的元件、小方框與文字 |
| (2) 第 1 格出現時隱藏 | PASS | r1：`first frame` 與 `loading hide reason=frame` 的 epoch 都是 1797775082.889，在 show（078.205）之後。其他 5 次也相同 |
| (3) 載入中按 `Esc` | PASS | r3：`t=11.508 play cancel ... via=Esc` 與 `loading hide reason=cancel t=11.508` 在同 1 格，同 1 格 `page=details back from play`。12.5 的截圖是詳細頁（非底色 713999 像素） |
| (3) 馬上再播放 | PASS | r3：13.000 `loading show kind=play`，`license request` 1 次（13.596），結束時 `license released` 1 次 |
| (3) 不同時間取消 | PASS | r3b：延遲快結束時（13.201）取消。再播放後 51 ms 又取消（14.200 → 14.251）。第 3 次照常開始。整次 `license request` 1 次、`license released` 1 次 |
| (4) 開始失敗 | PASS | r4：`loading hide reason=error t=10.514`（show 後 14 ms），`play error ... (測試注入的啟動失敗。)`。截圖是詳細頁，下方有「無法播放：測試注入的啟動失敗。」，「播放 第 1 季第 1 集」鍵可以再按（重試）。13.000 `Esc` 回到搜尋頁（`page=search back`）。`license request` 0 次 |
| (5) 全螢幕 | PASS | r5：載入截圖 1920×1080，非底色 723 像素，範圍 933,512..987,567，色差 0。播放器 `fullscreen=true`，播放截圖 1920×1080 |
| (5) 視窗 | PASS | r1：載入截圖與播放截圖（17）都是 1280×720 |
| (6) 換下一集（全螢幕） | PASS | r6f：`next transition start ... fullscreen=true` 與 `loading show kind=next` 都在 18.012。3 張截圖 1920×1080，非底色 720～722 像素，範圍 932,512..985,567，色差 0。`next transition end ... ms=3633 details_draws=0 list_draws=0`，之後 `hide reason=frame` |
| (6) 換下一集（視窗） | PASS | r6w：`loading show kind=next t=18.035`。3 張截圖 1280×720，非底色 717～722 像素，範圍 612,332..667,387，色差 0，和 (1) 相同。`ms=3470`，`details_draws=0 list_draws=0` |
| (6) 沒有舊畫面 | PASS | 7 次的 log 都沒有「準備播放」。載入中的截圖只有轉圈圖示 |
| (8) Netflix | PASS | 見下面 |
| log | PASS | 7 次的結束碼都是 0，`panic` 0 行，`unknown action` 0 行 |

## (8) Netflix

- **租約：** UX-LOADING（lead 發，到 22:26）。22:03 歸還。
- **第 1 次（`play`，沒有成功取消）：** 先用 `omniplay play <id>` 試，腳本在 1.0 秒按 `Esc`。`play` 指令在 license 後才開視窗，第 1 格在 0.914 秒就出現，`Esc` 變成結束播放。`license released`，沒有 E123。這次不算驗收。
- **第 2 次（`browse`）：** 用 `tools/nflease.py run` 開 `browse`。首頁第 1 排第 1 張（Netflix 影集）開詳細頁，再按 `Enter`。

```
[browse] t=9.002 script key=enter
[ui] loading show kind=play t=9.002
[browse] t=9.416 play cancel id=<id> via=Esc
[ui] loading hide reason=cancel t=9.416
[browse] t=9.416 page=details back from play
[browse] t=12.000 script key=enter
[ui] loading show kind=play t=12.000
[browse] t=12.831 license request
license ok: 2 usable key(s)
[ui] t=1.129 first frame (control bar shown since the first pass)
[ui] loading hide reason=frame
[browse] t=44.001 script key=escape
license released
[browse] t=44.360 play end via=Esc license released report_ms=0 release_ms=358
```

- 載入中取消（show 後 414 ms），沒有送 license 請求。第 2 次播放 32 秒，`license request` 1 次、`license released` 1 次。
- `E123`、`Quota`、`LEASE WARN` 0 行，`panic` 0 行，結束碼 0。

## 其他

- 控制列的閒置計時從播放器開啟時開始算，不從第 1 格開始。r5 的第 1 格在播放器開啟後 2.763 秒才出現，3.005 秒控制列就隱藏（`bar hidden (idle 3003ms)`），控制列只出現約 0.24 秒。17 秒的截圖整張都是底色（影片開頭是黑的，控制列已隱藏）。REQ-UX-070 沒有規定這個，不影響判定。開始播放較慢時，使用者可能看不到控制列，交 lead 判斷。
- (4) 的「重試」是再按詳細頁的播放鍵，畫面上沒有另外的重試鍵。和 platform 的判讀相同。
- r6 的第 1 集用 `10:key=enter` 開始，沒有設 `start-delay`，載入畫面只出現到第 1 格（約 1 秒）。

## 原始資料

- qa scratchpad 的 `ld/run.sh`、`ld/px.py`、`ld/bl.sh` 與各次的 log（本機，沒有 commit）。截圖判讀後刪除。

## v0.6.0-rc.1 重測

- **版本：** v0.6.0-rc.1（`ac350aa67`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `cfbbd0cc7c7c384a`）
- **判定：** PASS（不用帳號的範圍，帳號實測另記）
- **日期：** 2026-12-21 10:34～10:35
- **執行環境：** 每次用新的暫時 `HOME` 與 5 個 `XDG_*`。主 tree 的 `tools/headless.sh`，視窗 1280x720。設 `OMNIPLAY_NO_AUDIO=1`、`NFVIEW_UI_LAYOUT=1`。假資料是 `ac350aa67` 的 `tests/fixtures/browse` 與公開測試內容。負載：load average 27～41（其他 qa 助手同時在跑）。
- **腳本：** 先開「接力測試影集」的詳細頁（`2:key=enter;4:key=slash;5:text=接力;7:key=enter;8:key=enter`）。ld1 照 main 的 r1：`10:start-delay=3;10.5:key=enter`，10.6、12.5、17 截圖。ld3 照 main 的 r3：`10:start-delay=3;10.5:key=enter;11.5:key=escape;12.5:shot;13:key=enter`。

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| (1) 100 ms 內顯示 | PASS | ld1：`t=10.502 script key=enter` 與 `loading show kind=play t=10.502` 同 1 格（0 ms）。ld3：10.501 與 10.501 |
| (1) 載入畫面的內容 | PASS | ld1 的 10.665 與 12.544 截圖：1280x720，非底色 724 像素，範圍 612,332..667,387 與 619,332..667,387，色差 0，最亮 255。只有轉圈圖示 |
| (2) 第 1 格出現時隱藏 | PASS | ld1：`first frame` 與 `loading hide reason=frame` 的 epoch 都是 1797820477.201，在 show（1797820471.290）之後。ld3 的第 2 次播放也相同（1797820497.056） |
| (3) 載入中按 `Esc` | PASS | ld3：`t=11.512 play cancel id=89000101 via=Esc`、`loading hide reason=cancel t=11.512`、`page=details back from play` 同 1 格。12.543 的截圖是詳細頁（非底色 713999 像素，和 main 相同） |
| (3) 馬上再播放 | PASS | ld3：13.001 `loading show kind=play`，`license request` 1 次（13.560），結束時 `play end ... via=Esc license released` |
| (3) 不同時間取消、(4) 開始失敗、(5) 全螢幕、(6) 換下一集 | 引用 main | main 報告都是 PASS，這次沒有重做。(4) 的開始失敗流程另見 DEF-PLAY-DIRECT-EDGES 重測的 n3a |
| (5) 視窗 | PASS | ld1：載入截圖與播放截圖（17.064）都是 1280x720 |
| (8) Netflix | 帳號實測 | 帳號實測：見本節的「Netflix 帳號確認」 |
| 單元測試 | PASS | 引用 rc 的 `cargo test`（`docs/releases/v0.6.0-rc.1.log`）：`browse::tests::start_flag_failed_start ... ok`、`start_flag_cancel_then_join ... ok`、`transit_fail_and_back ... ok` |
| log | PASS | 2 次的結束碼都是 0，`panic` 0 行，`unknown action` 0 行 |

- 截圖判讀後已刪除。

### Netflix 帳號確認（2026-12-21，租約 RC-v0.6.0-NF）

- **依據：** `handoff/RC-v0.6.0-pm.md` 第 3 節。lead 發的租約，10:30 歸還。
- **方式：** `tools/nflease.py run` 開 rc.1 的 `browse` 1 次（10:29:03～10:29:46）。加主 tree 的 `tools/headless.sh`，聲音送到它的無聲裝置。設 `NFVIEW_AUDIO_STATS=1` 與 `NFVIEW_UI_LAYOUT=1`。不截圖。
- **腳本：** t=8 滑鼠移到第 0 排第 1 張，t=9.5 點卡片的 ▶，t=22 按 `→`（跳轉 1 次），t=34 按 `Esc`。
- **使用者的程序：** 開始前看使用者 browse 的 log，在 Netflix 首頁，沒有播放。

| 項目 | 結果 | log |
|---|---|---|
| 首頁的 Pinot | PASS | `[catalog] pinot cache: read from models.graphql assignment`，`section=netflix ready title=Netflix rows=20`。`pinot failed` 0 行，`pinot errors` 0 行 |
| 卡片 ▶ 直接播放 | PASS | `card play id=81739044`、`play direct load ... kind=show`、`play pick season=1 episode=6 id=81739063 resume=true`、`play request ... direct=true`、`play start position ... start_s=2282 (bookmark)`、`loading hide reason=frame`。`page=details open` 0 行 |
| 預設音軌 | PASS | `[nfsource] audio default lang=ko index=0 native=yes`。stats `track=韓語 [原始]` |
| 跳轉 | PASS | `seek via=right target=2299.867 from=2289.867`，`seek lowres=on generation 2`，`seek first frame ... after 343 ms`，`seek lowres end generation 2: back to 1920x1080 ... 698.0 ms after the seek` |
| 結束與 license | PASS | t=34.462 `play end id=81739063 via=Esc license released ... release_ms=447`，`page=home back from play id=81739044 top=0`。`license request` 1 次。`E123`、`Quota`、`LEASE WARN` 0 行，`panic` 0 行，結束碼 0 |
| 主打區 | 未驗證 | `billboard service=netflix id=83143797`（可以播放的電影）。主打區是季或還沒上線的情況沒有遇到，`[catalog] billboard:` 0 行 |
