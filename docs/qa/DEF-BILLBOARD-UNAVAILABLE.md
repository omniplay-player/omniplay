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
