# qa 報告：NF-AUDIO-PREF（Netflix 帳號實測）

- **Issue：** #389（PR #390）
- **合併 commit：** `d4f5e388`（0.6.0）。執行檔：用 `git archive` 取出後 build，31326544 bytes，和 platform 的報告相同。
- **日期：** 2026-12-19 17:10～17:34
- **租約：** `NF-AUDIO-PREF`（lead 發，到 17:49）。omniplay 每次播放用 `tools/nflease.py run`，一次一部，間隔 300 秒。17:34 歸還。
- **步驟：** lead 的 `qa-audiopref-lease-reply.md`，加上 lead 同意補做的 2 步（`qa-audiopref-midway.md`）。
- **執行環境：** 主 tree 的 `tools/headless.sh`。omniplay 換音軌的那次不設 `OMNIPLAY_NO_AUDIO`，聲音到無聲的 `nfnull`。其他次設 `OMNIPLAY_NO_AUDIO=1`。網頁版用 9336（CDP，`Runtime.evaluate` 只讀，換音軌時呼叫播放器的 `setAudioTrack` 1 次）。
- **片：** A 是 83162991，B 是 70129020（電影，都有日語［原始］、國語、英語）。
- **使用者的程序：** `w1A:pBV` 的 `omniplay-dev browse` 在選片畫面，沒有播放。qa 沒有對它送訊號或輸入。

## 結果：PASS

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| 單元測試、clippy、regress | PASS | 引用 `docs/test-reports/NF-AUDIO-PREF.md`：lib 888 passed，0 failed，regress `pass=16 diff=0` |
| log 有 1 行 `audio default`，不印片名與 id | PASS | 5 次播放都有 1 行，例如 `[nfsource] audio default lang=ja index=0 native=yes` |
| 選 manifest 清單的第 1 條 | PASS | 第 1 條是原文時選 `ja`（`native=yes`）。網頁版換成 `zh-TW` 後，選 `zh-TW`（`index=0`，`native=no`） |
| 第 1 條不是原文時也選第 1 條 | PASS | 步驟 6：`audio default lang=zh-TW index=0 native=no`，音軌面板的順序是 `國語 日語 [原始] 英語` |
| license | PASS | 5 次都是 `license released`。`E123`、`Quota`、`LEASE WARN`、`panic` 0 行 |
| 還原 | PASS | 網頁版把 A 換回 `ja`，再開 1 次：目前的音軌與清單第 1 條都是 `ja` |

## 步驟與結果

| 步驟 | 時間 | 端 | 動作 | 結果 |
|---|---|---|---|---|
| 1 | 17:10 | omniplay | 播 A 33 秒 | `audio default lang=ja index=0 native=yes`。X 是 `ja` |
| 2 | 17:21 | omniplay | 播 A，t=15 開音軌欄，下移 1 條，Enter，t=38 結束 | `audio switch done track=國語`。`[events]` 的 start、engage、stop 都是 ok |
| 3 | 17:22 | 網頁版 | 開 A 約 8 秒，只讀 | 目前的音軌與清單第 1 條都是 `ja`。國語（`zh-TW`）仍是第 2 條 |
| 4 | 17:27 | omniplay | 播 B 33 秒 | `audio default lang=ja index=0 native=yes` |
| 5 | 17:28 | 網頁版 | 開 A，換成 `zh-TW`，3 秒後離開 | 換音軌成功（`zh-TW`，清單第 2 條） |
| 6 | 17:33 | omniplay | 播 A 33 秒 | `audio default lang=zh-TW index=0 native=no`。音軌面板 `國語 日語 [原始] 英語` |
| 7 | 17:34 | 網頁版 | 開 A，換回 `ja`，離開。再開 1 次 A | 換回前是 `zh-TW`（第 1 條）。再開時是 `ja`，清單 `ja`、`zh-TW`、`en` |

- 步驟 2 第 1 次執行（17:15）設了 `OMNIPLAY_NO_AUDIO=1`。log 是 `audio track=國語 via=menu ignored (no audio)`，沒有換音軌。改成不設後重做。這是 qa 腳本的設定問題，不是缺陷。
- 步驟 3 的結果：omniplay 換音軌後，服務端沒有記住這個語言（NF-OBS-NEXT 第 45 項）。網頁版換音軌後，服務端有記住（步驟 6）。
- 步驟 4 在網頁版換音軌之前，所以 B 選原文 `ja`。

## 給 lead 的事項

- REQ-PLAY-065 的「omniplay 換音軌後，服務端記住選擇」沒有成立。PR #390 說明 omniplay 換音軌後，`event/1` 帶新音軌的 `audioTrackId`。但服務端沒有改音軌的順序。
- 網頁版換音軌的 3 秒內沒有 `event/1`。只有 2 種 log 請求（見 `docs/qa/NF-OBS-1219.md` 第 46 項）。服務端從哪個請求得知語言 **[不確定]**。
- 本任務的選擇規則（照 manifest 的順序）不受影響。

## 原始資料

- qa scratchpad 的 `ap/ap.sh`、`ap/s*.log`、`ap/w*.json`、`nfa/web_ap.mjs`（本機，沒有 commit）。

## v0.6.0-rc.1 重測

- **版本：** v0.6.0-rc.1（`ac350aa67`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `cfbbd0cc7c7c384a`）
- **判定：** PASS（不用帳號的範圍，帳號實測另記）
- **日期：** 2026-12-21（只引用 rc 的 `cargo test`，沒有執行 rc 執行檔）
- **執行環境：** 沒有執行。`play --fake` 與 `test-play` 播 Sintel，不經過 `nfsource`，不印 `audio default` 行。本任務沒有可以用假資料驗的項目

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| 1. 4 種音軌清單 | PASS | 引用 rc 的 `cargo test`（`docs/releases/v0.6.0-rc.1.log`）：`nfsource::tests::default_audio_is_first_in_manifest_order` 是 ok |
| 1. 引擎的音軌順序 | PASS | 同上：`netflix::tests::event_streams_follow_engine_audio_order`、`netflix::tests::pick_streams_regression` 都是 ok |
| 2. log 的音軌選擇行 | PASS | 同上：`nfsource::tests::audio_tracks_and_default` 是 ok |
| 3. Netflix 實測（`audio default` 行、manifest 第 1 條、license） | — | 帳號實測：見本節的「Netflix 帳號確認」。main 上的結果：PASS（5 次播放都有 1 行 `audio default`，`license released`） |
| 4. build、test | PASS | 引用 rc 的 `cargo test`（`docs/releases/v0.6.0-rc.1.log`）：lib `925 passed; 0 failed; 4 ignored`，`omniplay` 執行檔 `24 passed` |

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
