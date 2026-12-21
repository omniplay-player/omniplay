# qa 報告：DEF-SEEK-SHRINK（Netflix 帳號實測）

- **Issue：** #383（PR #384）
- **合併 commit：** `d214d464`（0.6.0）。執行檔：用 `git archive` 取出後 build，31323416 bytes，和 platform 的報告相同。
- **日期：** 2026-12-19 15:18～15:31
- **租約：** `DEF-SEEK-SHRINK`（lead 發，到 16:07）。每次播放用 `tools/nflease.py run`，一次一部。15:39 歸還。
- **執行環境：** 主 tree 的 `tools/headless.sh`，視窗 1280x720，全螢幕 1920x1080。設 `OMNIPLAY_NO_AUDIO=1`、`NFVIEW_UI_LAYOUT=1`。
- **腳本：**
  - 視窗：t=20～44 秒，每 6 秒按 1 次右鍵，共 5 次。
  - t=48 按 `F` 進全螢幕。
  - 全螢幕：t=52～76 秒，每 6 秒按 1 次右鍵，共 5 次。
  - t=80 按 `F` 離開全螢幕，t=83 按 `Q`。
- **使用者的程序：** `w1A:pBV` 的 `omniplay-dev browse` 在選片畫面，沒有播放。qa 沒有對它送訊號或輸入。

## 結果：PASS

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| 每次跳轉都有 `seek lowres=on` | PASS | 2 部片各 10 次跳轉，`lowres=on` 各 10 行，`lowres=off` 0 行 |
| `[ui] layout video` 的 `rect` 不變 | PASS | 見下表。視窗都是 `0,0,1280,720`，全螢幕都是 `0,0,1920,1080` |
| 跳轉後 0.4 秒截圖，寬度和跳轉前相同 | 改用 log 判定 | omniplay 不截服務的畫面（`shot refused: not test content`），帳號實測也不截圖。lead 同意用 `rect` 判定 |
| 長寬比正確 | PASS | `rect` 的比例 1280/720 = 1920/1080 = 1.778，和主檔 1920x1080 相同 |
| license | PASS | 2 次都是 `license released`。`E123`、`Quota`、`LEASE WARN`、`panic` 0 行 |

### 第 2 部：81697783（低解析度檔 720x480，和使用者回報的情形相同）

- log：`video streams: h264 heights [480, 1080], chosen 1080`、`seek lowres: 720x480 file for the first fragment after a seek (main 1920x1080)`。

| 模式 | `layout video` 的行 | 次數 |
|---|---|---|
| 視窗 | `rect=0,0,1280,720 tex=1920x1080` | 7 |
| 視窗 | `rect=0,0,1280,720 tex=720x480` | 5 |
| 全螢幕 | `rect=0,0,1920,1080 tex=1920x1080` | 6 |
| 全螢幕 | `rect=0,0,1920,1080 tex=720x480` | 5 |

- `tex=720x480` 時，`rect` 和主檔時相同。
- 修正前，720x480 的畫面照 3:2 畫：視窗是 1080x720，全螢幕是 1620x1080，都窄 15.6%（triage 報告的計算）。
- 換回主檔的時間（`seek lowres end`）是 391～1972 ms，10 次都有。

### 第 1 部：81205851（低解析度檔 768x432）

| 模式 | `layout video` 的行 | 次數 |
|---|---|---|
| 視窗 | `rect=0,0,1280,720`，`tex` 是 1920x1080 或 768x432 | 12 |
| 全螢幕 | `rect=0,0,1920,1080`，`tex` 是 1920x1080 或 768x432 | 9 |

- 768x432 本身就是 16:9，所以這部片在修正前也不會變窄。只用來確認流程與 `rect` 不變。
- 第 8 次跳轉沒有 `seek lowres end`。下 1 次跳轉在換回主檔之前發生。

## 其他

- 第 1 部播放前，同一次租約執行 1 次 `catalog home 10 1`：有 `pinot cache: read from models.graphql assignment`，`pinot failed` 與 `pinot errors` 都是 0 行。這是 TD-NF-FETCHMORE-ID（`ec4df2e1`）要確認的項目。
- 同一次租約的網頁版觀察寫在 `docs/qa/NF-OBS-1219.md`。

## 原始資料

- qa scratchpad 的 `ss/seek.sh`、`ss/seek.log`、`ss/seek2.log`（本機，沒有 commit）。

## v0.6.0-rc.1 重測

- **版本：** v0.6.0-rc.1（`ac350aa67`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `cfbbd0cc7c7c384a`）
- **判定：** PASS（不用帳號的範圍，帳號實測另記）
- **日期：** 2026-12-21 10:37～10:38
- **執行環境：** 每次用新的暫時 `HOME` 與 5 個 `XDG_*`。主 tree 的 `tools/headless.sh`，視窗 1280x720，全螢幕 1920x1080。設 `OMNIPLAY_NO_AUDIO=1`、`NFVIEW_UI_LAYOUT=1`。內容是公開測試內容 Sintel（`test-play 22`）。負載：load average 27～41（其他 qa 助手同時在跑）。
- **腳本：** ss1（視窗，照 platform 報告第 6 步）：`8:key=arrowright;14:key=arrowright`。ss2（全螢幕）：`3:key=f;8:key=arrowright;14:key=arrowright`。

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| 每次跳轉都有 `seek lowres=on` | PASS | ss1：`seek lowres=on generation 1: fragment 5 from the 364p file`、`seek lowres=on generation 2: fragment 8 from the 364p file`。ss2：`generation 1: fragment 4`、`generation 2: fragment 8`。4 次跳轉，`lowres=on` 4 行，`lowres=off` 0 行 |
| 換回主檔 | PASS | `seek lowres end`：ss1 3941.9 ms、1090.3 ms，ss2 916.5 ms、1823.4 ms，4 次都有 |
| 視窗的 `layout video` 的 `rect` 不變 | PASS | ss1：`rect=0,87,1280,545` 共 5 行，`tex` 是 1920x818 或 854x364 |
| 全螢幕的 `layout video` 的 `rect` 不變 | PASS | ss2：`fullscreen=true via=F` 後 `rect=0,131,1920,818` 共 5 行，`tex` 是 1920x818 或 854x364 |
| 長寬比 | PASS | 1280/545 = 2.349，1920/818 = 2.347，和主檔 1920x818 相同 |
| 比例不同的低解析度檔（Netflix 81697783 的 720x480） | 帳號實測 | 帳號實測：見本節的「Netflix 帳號確認」。Sintel 的 2 個檔比例相同，這次只確認流程與 `rect` |
| 單元測試 | PASS | 引用 rc 的 `cargo test`（`docs/releases/v0.6.0-rc.1.log`）：`video_out::tests::picture_rect_uses_the_display_size ... ok`、`video_out::tests::fit_rect_letterbox_and_pillarbox ... ok` |
| log | PASS | 2 次的結束碼都是 0，`panic` 0 行，`unknown action` 0 行，`cdm: nonmono=0 decode_errors=0` |

- ss2 在 8.6 秒取的截圖是跳轉後第 1 格出現前的畫面（`shot saved` 8.724，`seek frame shown` 8.879），不能用來比寬度。已刪除，判定只用 `rect`。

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
