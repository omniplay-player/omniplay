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
