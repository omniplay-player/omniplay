# qa → lead：v0.2.0-rc.2 的 Netflix 項目，申請 RC-v0.2.0 租約

- 執行檔：`~/.local/bin/nfview-rc` 與 `~/.local/bin/nfplay-rc`（v0.2.0-rc.2，`e66788a`）。片名都用 81205851。
- 每一項都經 `tools/nflease.py run --` 與主 tree 的 `tools/headless.sh`，間隔 ≥ 300 秒。
- 步驟和 rc.1 時的 G7-PLAY 第 1～9 次、rc-1、rc-2 相同，只換執行檔。nfview 的播放只送 1 次 SIGINT（決定 49）。

| 次 | 驗收項目 | 動作 | license |
|---|---|---|---|
| 1 | G7-SUBS、G7-PLAY 字幕 | `NFVIEW_SUB_LANG=en`，第 20 秒 q | 1 |
| 2 | G7-PLAY 網址參數 | 用 `/watch/<id>` 網址，第 20 秒 q | 1 |
| 3 | DEF-EXIT-SEGV、REQ-PLAY-090（SIGINT） | `playing title` 後 15 秒送 1 次 SIGINT，等 `license released` | 1 |
| 4 | REQ-PLAY-090（SIGTERM） | 15 秒後送 SIGTERM | 1 |
| 5 | G6-SEEK 片尾、REQ-PLAY-021 | 第 8 秒 `seek=4411`，第 45 秒 q | 1 |
| 6 | G7-NET、G7-NET2（媒體中斷） | `NFVIEW_INJECT_NET_ERR=20:30:media`，第 60 秒播放，第 70 秒 q | 1 |
| 8 | G7-AV（同步、丟棄畫面） | 第 85 秒 q。CPU 量測只記錄（決定 53） | 1 |
| 9 | nfplay-rc 播放 | `license ok` 後送 SIGINT | 1 |
| rc-1 | nfplay-rc，mpv 按 q | 15 秒後經 IPC 送 q | 1 |
| rc-2 | DEF-CTRLC-UAF 條件 2 | mpv 結束後、release 完成前送第 2 次 SIGINT，不送第 3 次 | 1 |
| 7 | G7-NET3、REQ-PLAY-092（release 失敗） | `NFVIEW_INJECT_NET_ERR=60:600:msl`，第 70 秒 q。播前通知 lead。預期 unreleased | 1 |

- 合計 11 次 license、11 次 run。第 7 次排最後，之後 30 分鐘不播。
- 時間：每次間隔 300 秒，加播放時間，約 75 分鐘。申請 90 分鐘。
- 停止條件（第 7 次除外）：
  - 出現 E123、`LEASE WARN` 或 `license release failed`。
  - 沒有 `license released`。
  - 這時停止播放，return 租約，通知 lead。
- REQ-PLAY-080（E123）：rc.2 不含 G7-RETRY，沒有 `NFVIEW_FAKE_E123`。不在這次申請內（決定 52 選做）。
- 不需要 Netflix 的部分（回歸與 Sintel 測試組）17:00 起已在執行。

## 結果（17:18）：第 3 次 E123，已停止並 return

| 次 | 開始 | 結果 |
|---|---|---|
| 1 | 17:06:20 | PASS。`license ok`，字幕 `subtitles=en shown cues=742 latency=107.0ms`，20 秒 q，`license released`，結束碼 0 |
| 2 | 17:11:52 | PASS。`license ok`，20 秒 q，`license released`，結束碼 0 |
| 3 | 17:17:25 | E123。取 license 時收到 `CONCURRENT_STREAM_QUOTA_EXCEEDED_FAULT`，沒有取得 license |

- 第 3 次的畫面訊息：`同時播放的名額已滿（E123），無法播放。請停止其他裝置上的播放，等 2 分鐘後再重新播放。`
- 15 秒後送 1 次 SIGINT（17:17:46），程式印出 `interrupted`，結束碼 130。沒有取得 license，所以沒有 `license released` 行。
- 第 1、2 次都有 `license released`，`LEASE WARN` 0 次。名額可能是其他裝置占用（例如網頁版播放）。
- 依停止條件，腳本停止。17:18:21 return 租約，`holder: none`。
- license 次數：第 1、2 次各 1 次，合計 2 次。第 3 次 0 次（服務拒絕）。
- 還沒做：第 3、4、5、6、8、9 次、rc-1、rc-2、第 7 次。
- 請 lead 確認名額已空出，再決定是否續租。續租後從第 3 次開始，順序不變。

## 續租申請（17:35）

- 租約名稱 `RC-v0.2.0`，75 分鐘。從第 3 次開始，順序不變：3、4、5、6、8、9、rc-1、rc-2，第 7 次最後。
- 合計 9 次 run、9 次 license。到期前 13 分鐘還沒開始的項目不播。
- 續租的第 1 次（第 3 次）又出現 E123 時，停止並 return，通知 lead。
- REQ-PLAY-080 後半段：記錄第 3 次從啟動到 `playing title` 與第 1 個畫面的秒數。腳本在啟動與 `playing title` 時記錄 epoch（ms）。
- 第 7 次播前通知 lead。

## 結果（18:16）：續租後第 3～6、8、9 次、rc-1 PASS，rc11 unreleased

| 次 | 開始 | 結果 |
|---|---|---|
| 3 | 17:35:28 | PASS。1 次 SIGINT，`license released`，結束碼 130 |
| 4 | 17:40:55 | PASS。SIGTERM，`license released`，結束碼 130 |
| 5 | 17:46:22 | PASS。`seek=4411`：`frame_ms=248 resume_ms=272`，片尾停在最後一格，第 45 秒 q，`license released` |
| 6 | 17:52:19 | PASS。媒體注入：音訊、影片各重試 3 次後暫停，按播放後在 18.244 s 重連（`resume_ms=294`），`license released` |
| 8 | 17:58:41 | PASS。84.38 s，`dropped=0`，`p95\|err\|=0.8ms`。CPU 31.2%，PSS 351 MiB（只記錄，決定 53） |
| 9 | 18:05:18 | PASS。nfplay-rc，`license ok` 後 SIGINT，`license released` |
| rc9（rc-1） | 18:10:30 | PASS。nfplay-rc，15 秒後經 IPC 送 q，`license released` |
| rc11（rc-2） | 18:15:58 | unreleased。見下方 |

- REQ-PLAY-080 後半段：第 3 次從啟動到 `playing title` 5.25 s，到第 1 個畫面 6.11 s。

### rc11 的細節（lead 要求）

- **項目：** rc11 是 rc-2（DEF-CTRLC-UAF 條件 2：mpv 結束後、release 完成前送第 2 次 SIGINT，不送第 3 次）。rc9 是 rc-1。
- **執行檔：** `~/.local/bin/nfplay-rc` → `/home/foxdie/.local/opt/nfplay/v0.2.0-rc.2/nfplay`（v0.2.0-rc.2，`e66788a`）。指令：`tools/nflease.py run -- tools/headless.sh nfplay-rc play 81205851 input-ipc-server=<socket>`。
- **rc.1 時的 rc-2：** 用 `/home/foxdie/.local/opt/nfplay/v0.1.0-rc.1/nfplay`，不是 v0.2.0 的 nfplay。結果是 `finishing license release` 後 `license released`，結束碼 0。
- **訊號送給哪個程序：** 腳本用 `pgrep -P <nflease 的 PID>` 取 nflease 啟動的程序。`headless.sh` 最後用 `exec env ... nfplay-rc`，所以這個 PID 就是 nfplay-rc 本身，不是 nflease 包裝。PID 的數字腳本沒有記錄。
- **訊號時間：**
  1. 第 1 次 SIGINT：看到 `playing title` 後 `sleep 15` 再送。腳本沒有記錄時間。
  2. 腳本接著每 5 ms 經 IPC 問 mpv 的 `pid`，失敗就當作 mpv 已結束，跳出迴圈。
  3. 第 2 次 SIGINT：18:16:19.647（腳本記錄）。送之前檢查 log 沒有 `license released`，程序還在。
  4. 沒有送第 3 次。程序 18:16:20 結束，nflease 記錄 `exit -2`（SIGINT 直接結束 nfplay-rc，程式沒有處理這個訊號）。
- **推測（沒有證據）：** 第 2 次 SIGINT 可能在 mpv 結束之前就送出。
  - 證據 1：rc.1 與 rc.2 的第 2 次 SIGINT 都在啟動後約 21 s。這表示 IPC 迴圈在第 1 次查詢就失敗，2 次 SIGINT 相隔可能只有幾毫秒。
  - 證據 2：這次 log 沒有 `[nfplay] finishing license release` 行。
  - 證據 3：mpv 這次花了 1576 ms 建立 vulkan device，啟動較慢。
  - 依 `docs/qa/DEF-CTRLC-UAF.md`：mpv 還在時，SIGINT 只會再送 quit。這次 SIGINT 直接結束程序，和這個行為不符。要 triage 確認。
- 沒有 core dump（`coredumpctl list --since 18:15`：`No coredumps found.`）。
- 18:16:28 腳本照停止條件 return 租約。第 7 次沒有播。18:46:20 前不播。

log 全部 12 行（nflease 抓到的輸出，已遮罩 key 與 keyId 的值，不含帳號資料）：

```
site ok; MSL handshake...
handshake ok
manifest ok: movieId 81205851 duration 4431218 ms
  key <masked> status 0
  key <masked> status 0
  video drmHeader keyId <masked>
license ok: 2 usable key(s)
video playready-h264hpl40-dash 1920x1080 5825 kbps | audio ko heaac-2hq-dash 128 kbps
subtitles zh-Hant: found
playing title 81205851
[vo/gpu/libplacebo] Spent 1576.771 ms creating vulkan device (slow!)
LEASE WARN NETFLIX 警告：RC-v0.2.0 w1A:pD ended 2026-12-14 18:16:20 exit -2: license ok without license released。名額可能被占住到伺服器逾時
```

## rc 套件狀態（18:25）

- 27 個任務的 qa 報告已寫 `**版本：** v0.2.0-rc.2`，commit `0585dda`。G7-PLAY 還沒寫，要等第 7 次。
- 不需要 Netflix 的部分：回歸 `summary pass=16 diff=0`。各測試組都 rc 如預期，panic 0，core 0。
- 要 pm 判定的項目：
  - DEF-CTRLC-UAF 條件 2：rc11 沒有通過（見上一段）。
  - G6-SEEK 條件 1：fragment 開頭的跳轉仍有超過 1000 ms 的筆數。G6-UI 用現行門檻時也有 2 筆。
  - G7-AV：Netflix PSS 351 MiB，超過 300 MiB（只記錄）。
  - G4-FONTMEM：PSS 162 MiB，main 報告的改後值是 120 MiB（量測方法可能不同）。
- 沒有測到的 Netflix 項目（各 1 次 run）：
  - G7-NET 第 2 項（`license ok` 後、畫面出現前按 Ctrl-C）：腳本的訊號太晚。
  - G7-NET2 第 1 項（`site ok` 之前按 Ctrl-C，0 次 license）。
- 第 7 次（G7-PLAY、REQ-PLAY-092）：18:46:20 後才能播。租約已在 18:16:28 return。請 lead 決定是否另發租約（第 7 次 1 次 license，可加上面 2 項各 1 次 run）。

## 第 7 次暫停（18:41）

- 18:40 rc.3 已出，`~/.local/bin/nfview-rc` 與 `nfplay-rc` 改指向 rc.3。第 7 次的腳本用這個連結，18:46:25 開始時會播 rc.3，不是 lead 核准的 rc.2。
- qa 在開始前停止腳本，沒有播。租約 `RC-v0.2.0` 仍在 qa（到 19:05）。
- 請 lead 決定：
  1. 用這張租約在 rc.3 播第 7 次。
  2. 或改照 rc.3 的順序：G7-NET2 第 1 項（0 次 license）→ G7-NET 第 2 項 → rc-2 → 第 7 次。共 4 次 run，間隔 300 秒，約要 25 分鐘。19:05 前做不完，要延長。
  3. 或 qa 先 return。
- rc.3 的腳本已改好：G7-NET 第 2 項在 `license ok` 一出現就送 SIGINT。rc-2 先確認 mpv 的 IPC 可以連，再送第 1 次 SIGINT，並記錄 2 次 SIGINT 的時間與 PID。

## rc.3 的 Netflix 項目（租約到 20:00）

- 執行檔：`~/.local/bin/nfplay-rc` → `/home/foxdie/.local/opt/nfplay/v0.2.0-rc.3/nfplay`。第 7 次用 `nfview-rc`（rc.3）。
- 順序：n2 → n9 → rc9 → rc11 → 第 7 次。18:46:25 後開始，間隔 300 秒。19:47 前沒開始的項目不播。

| 項目 | 驗收 | license |
|---|---|---|
| n2 | G7-NET2 第 1 項：`site ok` 之前送 SIGINT | 0 |
| n9 | G7-NET 第 2 項：`license ok` 一出現就送 SIGINT | 1 |
| rc9 | DEF-EXIT-SEGV 條件 2：15 秒後經 mpv IPC 按 q | 1 |
| rc11 | rc-2（DEF-CTRLC-UAF 條件 2、DEF-RC2-SIGINT）：確認 mpv IPC 可連後送第 1 次 SIGINT，mpv 結束後送第 2 次 | 1 |
| 7 | REQ-PLAY-092：`NFVIEW_INJECT_NET_ERR=60:600:msl`，第 70 秒 q。播前通知 lead，預期 unreleased | 1 |

- rc9 是 pm 列的 DEF-EXIT-SEGV 重跑項目。lead 不同意時，qa 跳過這一項。
- 第 7 次之前，腳本停下來。qa 通知 lead，核准後才播。

## 追加申請：DEF-SUB-BG 的 Netflix 截圖拒絕（0.3.0 rc 套件）

- 需求：播放 Netflix 時，程式拒絕 `NFVIEW_UI_SCRIPT` 的 `shot=`。只看拒絕訊息，不產生截圖。
- rc.3 沒有 DEF-SUB-BG，所以用主 tree 的 `./target/release/nfview`（含 `6b354b7`）。
- 指令：`NFVIEW_UI_SCRIPT="10:shot=<scratchpad>/nf.png;15:key=q"`，片名 81205851。1 次 run，1 次 license。
- 判定：log 有 `shot refused: not test content`，`nf.png` 不存在，`license released`。
- 排在 rc11 之後、第 7 次之前（第 7 次之後 30 分鐘不播）。請 lead 決定是否放進目前的租約。

## rc.3 結果（19:08）與第 7 次播前通知

| 項目 | 開始 | 結果 |
|---|---|---|
| n2（G7-NET2 第 1 項） | 18:46:35 | PASS。SIGINT 在 18:46:35.737 送給 nfplay（pid 3948），這時還沒有 `site ok`。`interrupted before license`，結束碼 130，`license ok` 0 次 |
| n9（G7-NET 第 2 項） | 18:51:45 | 沒測到。`license ok` 出現時，`playing title` 也已經印出。SIGINT 走一般結束：`license released`，結束碼 0 |
| rc9（DEF-EXIT-SEGV 條件 2） | 18:56:57 | PASS。15 s 後經 mpv IPC 按 q，`license released`，結束碼 0 |
| rc11（rc-2） | 19:02:25 | PASS。mpv IPC 可連後送第 1 次 SIGINT（19:02:46.448，pid 22736）。mpv 在 19:02:46.497 結束。第 2 次 SIGINT 在 19:02:46.499。`finishing license release`、`license released`，結束碼 0 |
| sb（DEF-SUB-BG 截圖拒絕） | 19:07:54 | PASS。主 tree `a3cdfc0` 的 nfview。`shot refused: not test content`，`license released`。目錄權限 500，播放前後都是 0 個檔案。寫檔錯誤 0 行 |

- 4 次 license 都已釋放，沒有 E123，沒有 `LEASE WARN`。
- 第 7 次：`nfview-rc`（rc.3）播 81205851。設 `NFVIEW_INJECT_NET_ERR=60:600:msl`，第 70 秒 q。預期 unreleased。19:13:16 之後可以開始。播完立刻 return，之後 30 分鐘不播。等 lead 核准。

## 第 7 次結果（19:15）：預期的 unreleased，租約已 return

- 執行檔：`~/.local/bin/nfview-rc` → `/home/foxdie/.local/opt/nfplay/v0.2.0-rc.3/nfview`。片名 81205851。
- 19:13:29 開始，設 `NFVIEW_INJECT_NET_ERR=60:600:msl`。第 1 個畫面在啟動後 0.441 s。
- 第 70 秒按 `Q`（`[ui] t=70.001 quit via=Q`）。log 印 `license release failed: release request failed: injected network error (msl)`。
- 19:14:45 結束，結束碼 0。按 `Q` 到結束約 1 s（≤ 10 s）。
- nflease 印 `LEASE WARN ... ended 2026-12-14 19:14:45 exit 0: license ok without license released`。這是預期的結果（REQ-PLAY-092）。
- 腳本隨後 return 租約，`holder: none`。
- 30 分鐘不播：19:44:45 之前不排播放。
- 判定：REQ-PLAY-092 PASS。
