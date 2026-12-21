# qa 報告：DEF-BILLBOARD-UNAVAILABLE 診斷與 NF-OBS-NEXT 第 53 項

- **依據：** triage 的執行步驟與診斷 build（基底 main `fc388ba0`，首頁的 Falcor `videos` 請求多讀 `availability`，印 `[diag-bb]` 行），lead 核准。
- **日期：** 2026-12-20
- **租約：** DEF-BILLBOARD-UNAVAILABLE（lead 發，到 23:31）。23:00 歸還。
- **omniplay：** 用 `tools/nflease.py run` 執行 triage 的 `diag-bb.sh` 2 次（22:54、23:00，中間等 300 秒）。每次只執行 1 次 `catalog home 1 1`。不播放，不開視窗。結束碼都是 0。
- **網頁版：** lead 開的測試瀏覽器（CDP 9336）。首頁開 11 次。只點「更多資訊」，沒有點「播放」「提醒我」、海報、圖片與集的列。結束時回到 `about:blank`。
- **記錄規則：** 只記鍵名、型別、布林值、鍵的文字與片 id。不記片名與簡介。

## omniplay 的 `[diag-bb]`

第 1 次（22:54:11）的所有 `[diag-bb]` 行：

```
[diag-bb] pinot entity type=object<PinotStandardBillboardEntityTreatment> keys=__typename:string,allAvailabilityEvidenceByEventWindowState:null,allCalloutsByEventWindowState:null,availabilityEvidence:null,buttons:array[2],callouts:object<Callouts>,contextualArtwork:object<PinotContextualArtwork>,contextualSynopsis:object<PinotContextualSynopsis>,displayString:string,id:string,loggingData:object<PinotEntityLoggingData>,promoVideo:object<PromoVideo>,promotedEntity:object<Season>
[diag-bb] pinot buttons=array[2]
[diag-bb] pinot buttons[0] type=object<PinotHawkinsButton> keys=__typename:string,displayString:string,leadingIconToken:string,onPress:object<PinotEntityPlaybackAction>
[diag-bb] pinot buttons[1] type=object<PinotHawkinsButton> keys=__typename:string,displayString:string,leadingIconToken:null,onPress:object<PinotNavigateToDisplayPageAction>
[diag-bb] pinot availabilityEvidence type=null keys=
[diag-bb] pinot callouts type=object<Callouts> keys=__typename:string,inFocus:array[0]
[diag-bb] falcor role=row id=81167119 availability=atom value_keys=isPlayable:bool,unplayableCause:null isPlayable=true availabilityDate=no
[diag-bb] falcor role=billboard id=80031789 availability=atom value_keys=isPlayable:bool,unplayableCause:null isPlayable=true availabilityDate=no
```

- 主打片 `80031789`：Falcor 的 `availability.isPlayable` 是 `true`，`unplayableCause` 是 `null`，沒有 `availabilityDate`。
- Pinot 主打區的 `promotedEntity` 是 `Season`（不是 `Show` 或 `Movie`）。`buttons[0]` 的 `onPress` 是 `PinotEntityPlaybackAction`（播放），`buttons[1]` 是 `PinotNavigateToDisplayPageAction`（更多資訊）。`availabilityEvidence` 是 `null`。
- 2026-12-20 22:34 與 22:40（DEF-PLAY-OPENS-DETAIL 的 Netflix 實測）播放同 1 個 id `80031789` 時，服務回 `NON_PLAYABLE_ENTITY_TYPE`（「Viewable entity type is not playable」，E100）。當時 omniplay 的詳細資料把它當成 `kind=movie`。
- **[推論]** 主打區推的是「季」。omniplay 把季的 id 當成可以播放的影片送出，服務回「這個種類不能播放」。這不是「還沒上線」。判讀由 triage 做。

第 2 次（23:00:35）：沒有任何 `[diag-bb]` 行，只有 `[catalog] site`、`pinot cache`、`home` 3 行。這次的首頁快取沒有主打區（網頁版在同一段時間也沒有主打區，見下面）。

## 第 53 項：網頁版的主打區

主打區每次開首頁都可能不同。11 次中有 3 次有主打區。

| 時間 | 主打區的鍵（文字／`aria-label`） | 主打區的文字（不含片名與簡介） | 點「更多資訊」的結果 |
|---|---|---|---|
| 22:54:49 | `play-video-button`「播放」、`billboard-more-info`「更多資訊」 | 節目、劇情、2014、迷你影集、10+ | 沒有點到（腳本取到看不見的那個鍵，座標 0,0；頁面沒有變化） |
| 22:55:11 | `play-video-button`「播放」／「播放」、`billboard-more-info`「更多資訊」 | 節目、劇情、2012、迷你影集、13+ | 開詳細視窗（`?jbv=70278883`），有播放鍵（`href` `/watch/<id>`，「播放」）與選集清單 |
| 22:55:32 | `add-to-remind-me`「提醒我」／「提醒我」、`billboard-more-info`「更多資訊」 | 電影、紀錄片、2026、1 小時 7 分鐘、10+ | 開詳細視窗（`?jbv=82087525`），**沒有播放鍵**，有 `add-to-remind-me`「提醒我」，沒有選集清單 |
| 其他 8 次（22:55:57 起） | 沒有主打區（`data-uia=billboard` 0 個） | — | — |

- **還沒上線的片：** 主打區沒有「播放」，換成「提醒我」鍵（`data-uia=add-to-remind-me`）。詳細視窗也沒有播放鍵，只有「提醒我」。主打區沒有上線日期的文字。
- **可以播放的片：** 主打區是「播放」與「更多資訊」。
- 「提醒我」沒有點。點了會改帳號的提醒清單。之後的 8 次首頁都沒有主打區，沒有機會點了再還原。
- 網頁版這 3 次的主打片 id 都不是 `80031789`。omniplay 第 1 次的主打片和網頁版不是同 1 部，所以不能直接比對同 1 部片的鍵。
- NF-OBS-1220（2026-12-20 21:15 左右）的主打區「更多資訊」的 `aria-label` 是「精選內容：<片名>, 第 N 季」，也是以「季」為單位的主打。

## 第 4 步（主打片換成可以播放的片）

- omniplay 第 2 次讀首頁時沒有主打區，所以沒有記到「換成可以播放的片」。
- 網頁版 22:55:11 那次是可以播放的片（「播放」鍵，詳細視窗有播放鍵）。

## 原始資料

- qa scratchpad 的 `bb/d1.txt`、`bb/d2.txt`（`diag-bb.sh` 的輸出）、`nfa/web_bb*.mjs` 與輸出的 JSON（本機，沒有 commit）。JSON 的 `selfScan` 0 筆。

## 診斷 2（2026-12-20 23:09～23:20）

- **依據：** triage 的執行步驟（基底 main `2339b60c` 的診斷 build，`diag-bb2.sh`），lead 核准。
- **租約：** DEF-BILLBOARD-UNAVAILABLE（lead 發，到 23:39）。23:20 歸還。不用 9336。
- **omniplay：** 用 `tools/nflease.py run` 執行 `diag-bb2.sh` 3 次（23:09:17、23:14:42、23:20:05，每次之間等 300 秒）。每次送 `catalog home 1 1` 1 次與 `catalog details` 3 次（80031789、82087525、81167119）。不播放，不開視窗。結束碼都是 0。
- **主打區：** 3 次都沒有主打區（沒有 `pinot` 開頭的行）。triage 要看的 `pinot promotedEntity` 的鍵，這次沒有資料。

3 次的 `[diag-bb2]` 行都相同：

```
[diag-bb2] falcor role=details id=80031789 summary.type=season summary_keys=id:number,isOriginal:bool,length:number,liveEvent:object,type:string,unifiedEntityId:string availability=$atom value_keys=isPlayable:bool,unplayableCause:null isPlayable=true unplayableCause=null
[diag-bb2] falcor role=details id=82087525 summary.type=movie summary_keys=id:number,isOriginal:bool,liveEvent:object,type:string,unifiedEntityId:string availability=$atom value_keys=isPlayable:bool,unplayableCause:string isPlayable=false unplayableCause=string:NOT_AVAILABLE_FOR_ED
[diag-bb2] falcor role=details id=81167119 summary.type=show summary_keys=id:number,isOriginal:bool,liveEvent:object,type:string,unifiedEntityId:string availability=$atom value_keys=isPlayable:bool,unplayableCause:null isPlayable=true unplayableCause=null
```

- `80031789`：`summary.type` 是 `season`。`summary` 的鍵沒有影集 id 的鍵（只有 `id`、`isOriginal`、`length`、`liveEvent`、`type`、`unifiedEntityId`）。`isPlayable` 是 `true`。
- `82087525`（網頁版主打區顯示「提醒我」的電影）：`isPlayable` 是 `false`，`unplayableCause` 是 `NOT_AVAILABLE_FOR_ED`。
- `81167119`（對照組的影集）：`summary.type` 是 `show`，`isPlayable` 是 `true`。

## 修正的實測（issue #406，2026-12-20～21）

- **合併 commit：** `1d985d0f`（PR #407，0.6.0）。執行檔：用 `git archive` 取出後 build，31394720 bytes，和 platform 的報告相同。
- **方式：** `browse --fake` 8 次，Netflix 帳號 `browse` 3 次。

### 結果：PASS（Netflix 的季與還沒上線的主打片沒有遇到）

- 假資料的 8 次都符合驗收 1、4。
- Netflix 第 3 次的主打片是可以播放的電影，主打區「播放」播出影片。主打區是季、還沒上線的情況，3 次都沒有遇到，這 2 種 log 沒有在 Netflix 確認。

### 假資料（8 次）

- **執行環境：** 每次用新的暫時 `HOME` 與 5 個 `XDG_*`。開視窗的指令加主 tree 的 `tools/headless.sh`，視窗 1280x720。設 `OMNIPLAY_NO_AUDIO=1` 與 `NFVIEW_UI_LAYOUT=1`。
- **假資料：** 取自 `1d985d0f`。把 `tests/fixtures/browse` 複製到 qa scratchpad，再用 `jq` 把 `home-ux.json` 的 `billboard` 換成 1 種變體。變體取自 `billboard-variants.json`，方法照 `docs/usage.md`。保留 `profiles.json`，t=1 按 `Enter` 選設定檔。
- **腳本（sr、si、sn、np）：** t=4 按 `↑`，t=6 按 `→`，t=8 按 `Enter`，t=11 按 `Esc`。每次按鍵的前 1 秒截圖。

| 次 | 變體／操作 | log（摘要） | 截圖 |
|---|---|---|---|
| sr | `season_show_ref` | `billboard service=netflix id=81001`。`↑`：`focus billboard=play`。`→`：`focus billboard=info`。`Enter`：`billboard info id=81001`、`page=details open id=81001 kind=show` | 主打區是影集 81001，有「播放」與「更多資訊」 |
| si | `season_show_inline` | 同 sr | 同 sr |
| sn | `season_no_show` | `billboard service=netflix none`。`↑`：`focus bar=home` | 沒有主打區。首頁從 Netflix 分區的第 1 排開始，焦點框在第 1 張卡片 |
| np | `not_playable` | `billboard service=netflix id=81005 buttons=info`。`↑` 與 `→` 都是 `focus billboard=info`。`Enter`：`billboard info id=81005`、`page=details open id=81005 kind=movie` | 主打區只有「更多資訊」，焦點框在這個鍵 |
| npk | `not_playable`，`↑`、`←`、`Enter` | `←` 後仍是 `focus billboard=info`。`Enter`：`billboard info id=81005`、`page=details open` | — |
| srp | `season_show_ref`，`↑`、`Enter`（播放） | `billboard play id=81001`、`play direct load id=81001 kind=show`、`play request id=95001000 title=81001 direct=true`。`license request` 1 次。`Esc`：`license released`、`page=home back from play id=81001 top=0` | — |
| base | 原本的 `home-ux.json`（主打片 81005，可以播放） | `billboard service=netflix id=81005`（沒有 `buttons=info`）。`↑`：`focus billboard=play`。`→`：`focus billboard=info` | — |
| cf | 原本的假資料，卡片 ▶，`--fake-fail details:4:60` | `card play id=81145`、`loading hide reason=error`、`card play dropped id=81145: details failed`、`page=details open id=81145 (direct play failed)` | — |

- 8 次的結束碼都是 0，`panic` 0 行，`unknown action` 0 行。
- 8 次的 log 都沒有季的 id `91011`。
- np、npk 沒有 `billboard play` 與 `play request` 行。
- cf：卡片入口的 log 字樣是 `card play dropped`，和入口相符（DEF-PLAY-DIRECT-EDGES 與 DEF-PLAY-OPENS-DETAIL 的 qa 報告記的字樣問題已改）。
- 假目錄不印 `[catalog] billboard:` 行，這 3 種 log 引用 platform 報告的單元測試結果（ok）。

### Netflix（3 次）

- **租約：** DEF-BILLBOARD-UNAVAILABLE（lead 發，到 00:23）。00:06 歸還。不用 9336，不截圖。
- **方式：** 用 `tools/nflease.py run` 開 `browse` 3 次，每次之間等 300 秒。腳本相同：t=8 按 `↑`，t=9 按 `Enter`，t=32 按 `Esc`。

| 次 | 時間 | log（摘要） | 結果 |
|---|---|---|---|
| r1 | 23:53:22 | `billboard service=netflix none`。沒有 `[catalog] billboard:` 行。`↑`：`focus bar=home` | 首頁資料沒有主打片。不播放 |
| r2 | 23:59:12 | 同 r1 | 同 r1 |
| r3 | 00:05:01 | `billboard service=netflix id=83143797`（沒有 `buttons=info`），沒有 `[catalog] billboard:` 行。`focus billboard=play`，`Enter`：`billboard play`、`play direct load ... kind=movie`、`play request ... direct=true`（9.211）。`first frame` 後 `loading hide reason=frame` | 主打片是可以播放的電影，影片播出。22 秒後 `Esc`：`license released`（`release_ms=343`）、`page=home back from play ... top=0`、`focus row=0 col=0` |

- 3 次的 `license request`：r1、r2 0 次，r3 1 次（`license released` 1 次）。`E100`、`NON_PLAYABLE_ENTITY_TYPE`、`E123`、`Quota`、`LEASE WARN` 0 行，`panic` 0 行，結束碼都是 0。
- r3 補上 DEF-PLAY-OPENS-DETAIL 待補的「主打區『播放』在 Netflix 播出影片」。
- 主打區是季（`season mapped to show` 或 `skipped kind=`）與還沒上線（`not playable cause=`、`buttons=info`）的 log，3 次都沒有遇到。主打區每次開首頁都可能不同，要確認時請 lead 再安排。

### 原始資料

- qa scratchpad 的 `bu/run.sh`、`bu/bl.sh` 與各次的 log（本機，沒有 commit）。截圖判讀後刪除。

## v0.6.0-rc.1 重測

- **版本：** v0.6.0-rc.1（`ac350aa67`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `cfbbd0cc7c7c384a`）
- **判定：** PASS（不用帳號的範圍，帳號實測另記）
- **日期：** 2026-12-21 10:36～10:37
- **執行環境：** 每次用新的暫時 `HOME` 與 5 個 `XDG_*`。主 tree 的 `tools/headless.sh`，視窗 1280x720。設 `OMNIPLAY_NO_AUDIO=1`、`NFVIEW_UI_LAYOUT=1`。假資料：`ac350aa67` 的 `tests/fixtures/browse` 複製到工作目錄，照 `docs/usage.md` 用 `jq` 把 `home-ux.json` 的 `billboard` 換成 `billboard-variants.json` 的 1 種變體。負載：load average 27～41（其他 qa 助手同時在跑）。
- **腳本：** np（`not_playable`）：`1:key=enter;3:shot;4:key=arrowup;6:key=arrowright;8:key=enter;11:key=escape;12:key=q`。srp（`season_show_ref`）：`1:key=enter;4:key=arrowup;6:key=enter;11:key=escape;12:key=q`。

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| 還沒上線的主打片只有「更多資訊」 | PASS | np：`billboard service=netflix id=81005 buttons=info`。`↑`：`focus billboard=info`。`→`：`focus billboard=info`。`Enter`：`billboard info id=81005`、`page=details open id=81005 kind=movie`。3 秒的截圖：主打區只有「更多資訊」鍵。`billboard play` 與 `play request` 0 行 |
| 主打區是季時改成影集 | PASS | srp：`billboard service=netflix id=81001`。`↑`：`focus billboard=play`。`Enter`：`billboard play id=81001`、`play direct load id=81001 kind=show`、`play request id=95001000 title=81001 direct=true`。`license request` 1 次。`Esc`：`play end id=95001000 via=Esc license released`、`page=home back from play id=81001 top=0`。季的 id `91011` 0 行 |
| sr、si、sn、npk、base、cf | 引用 main | main 報告都是 PASS，這次沒有重做 |
| Netflix | 帳號實測 | 帳號實測：見本節的「Netflix 帳號確認」 |
| 單元測試 | PASS | 引用 rc 的 `cargo test`（`docs/releases/v0.6.0-rc.1.log`）：`catalog_pinot::tests::promoted_season_to_show ... ok`、`catalog::tests::billboard_season_mapped_to_show ... ok`、`billboard_season_skipped ... ok`、`availability_parse ... ok`、`home_billboard_rows ... ok`、`billboard_not_playable ... ok`、`browse_home::tests::billboard_season_variants ... ok`、`billboard_not_playable_info_only ... ok` |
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
