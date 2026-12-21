# qa 報告：TD-LOADER-STALE

- **Issue：** #366（PR #368）
- **合併 commit：** `02007671`（0.6.0）。執行檔：用 `git archive` 取出後 build，31300600 bytes，和 platform 的報告相同。
- **日期：** 2026-12-18 21:05～21:16
- **執行環境：**
  - 每次用新的暫時 `HOME` 與 4 個 `XDG_*`。
  - 加主 tree 的 `tools/headless.sh`，設 `OMNIPLAY_NO_AUDIO=1` 與 `NFVIEW_UI_LAYOUT=1`。
  - 指令是 `browse --fake tests/fixtures/browse`，假資料取自 `02007671`。
  - 只用假資料與 Sintel，沒有送服務的請求。
- **共用的操作：**
  - `1:key=enter` 選設定檔。
  - t=6.00 起每 30 ms 按 1 個鍵：排 0、1、2 各按右鍵 11 次，排之間按下鍵（和 platform 相同）。
  - 排 0、1 的請求開始執行，排 2 排隊。
- **延遲：** 每個排請求多等 3000 ms。issue 的 `0:5000:1` 無法讓 3 排同時排隊，和 PR、platform 相同。

## 結果：PASS

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| 1. 單元測試 | PASS | 引用 `docs/test-reports/.merge-PR-368.log`：`stale_rows_dropped_at_page_switch`、`stale_rows_dropped_at_profile_switch`、`stale_rows_dropped_when_leaving`、`loader_current_not_queued`、`queued_suffix_from_loader`、`prefetch_two_requests_at_once` 都是 ok。lib `879 passed; 0 failed; 4 ignored` |
| 2. 換頁 | PASS | 見下方「換頁」 |
| 切設定檔（補充） | PASS | 見下方「切設定檔」 |
| 離開選片畫面（補充） | PASS | 見下方「開始播放」 |
| 沒有換頁（對照） | PASS | 見下方「沒有換頁」 |
| ` queued` 字尾 | PASS | 4 種執行的排 2 都是 `row=2 request from=20 ahead=9 queued`。排 0、1 沒有字尾 |
| log | PASS | 7 次執行的結束碼都是 0，`panic` 0 行 |

- 判讀方式：`[netdelay] catalog.netflix row waits` 是排請求真的開始執行的那 1 行。數這行的數目，就知道排 2 的請求有沒有執行。

### 換頁（`NFVIEW_INJECT_NET_DELAY=0:5000:3000:catalog.netflix`）

- t=7.08 點「節目」，t=11 點「首頁」，再下鍵 2 次、右鍵 1 次。

```
[browse] t=6.275 row=0 request from=20 ahead=9
[netdelay] catalog.netflix row waits 3000 ms at 6.384s
[browse] t=6.642 row=1 request from=20 ahead=9
[netdelay] catalog.netflix row waits 3000 ms at 6.750s
[browse] t=6.992 row=2 request from=20 ahead=9 queued
[browse] t=7.142 page=shows open services=netflix,disney
[browse] t=7.142 loader drop stale rows=1
[browse] t=9.776 row=0 loaded from=20 count=6 ms=3500 total=26 next=- left=7 col=11
[browse] t=10.143 row=1 loaded from=20 count=45 ms=3501 total=65 next=65 left=7 col=11
[browse] t=11.042 page=home shown
[browse] t=11.609 row=2 request from=20 ahead=8
[netdelay] catalog.netflix row waits 3000 ms at 11.717s
[browse] t=15.110 row=2 loaded from=20 count=40 ms=3500 total=60 next=- left=8 col=12
```

- 換頁的同一時間印 `loader drop stale rows=1`。
- 排 0、1 回來、名額空出後，到回首頁前沒有第 3 行 `row waits`。排 2 的舊請求沒有執行。
- 回首頁後焦點移到排 2，排 2 再送 1 次請求並到達。`loading` 沒有卡住。

### 切設定檔（延遲同上）

- t=7.08 點頂端列的「設定檔」，下鍵 1 次，`Enter`。

| 時間 | log |
|---|---|
| t=6.990 | `row=2 request ... queued` |
| t=8.301 | `profile changed: reload`，同一時間 `loader drop stale rows=1` |
| t=9.778、10.143 | 排 0、1 的回應：`drop stale Home pgen=3 now=8`（generation 已換，回應丟棄） |
| t=11.803 | 新設定檔的首頁 `ready rows=11` |

- 整個執行中 `row waits` 只有 2 行（排 0、1）。排 2 的請求沒有執行。
- 切完設定檔後，焦點在 `row=11`（Disney+ 的分區），腳本的下鍵沒有回到 Netflix 的排 2。所以這次沒有驗證排 2 回到畫面後再送請求。單元測試 `stale_rows_dropped_at_profile_switch` 有驗證。
- 對照：前 1 個 main（`191cc56e`）用同一個腳本，排 2 的請求也沒有執行，焦點也是 `row=11`，但沒有 `loader drop stale` 這行。舊版在新的首頁請求送進 Loader 時就清掉了等待中的排，只是沒有 log。PR #368 的說明也寫了這點。

### 開始播放（`NFVIEW_INJECT_NET_DELAY=5:2.3:3000:catalog.netflix`）

- 排完 3 排後，上鍵 3 次到看板的「播放」，t=7.45 按 `Enter`。t=13 按 `Esc` 結束播放，t=14 按 `Esc` 回首頁，再下鍵 3 次、右鍵 2 次。
- 延遲只加在 5～7.3 秒。看板的播放要先讀詳細資料，延遲也加在詳細資料上時，播放會在排 2 開始執行之後才開始。
- 2 次執行（leave4、leave5）的結果相同。leave4：

```
[browse] t=7.000 row=2 request from=20 ahead=9 queued
[browse] t=7.957 play prepare id=81005
[browse] t=7.965 loader drop stale rows=1
[browse] t=8.412 playing id=81005 title=81005 start_ms=455 attempt=1
[browse] t=9.786 row=0 loaded from=20 count=6 ms=3501 total=26 next=- left=7 col=11
[browse] t=10.137 row=1 loaded from=20 count=45 ms=3503 total=65 next=65 left=7 col=11
[browse] t=13.021 play end id=81005 via=Esc license released report_ms=0 release_ms=18
[browse] t=14.000 page=home back top=0
[browse] t=15.402 row=2 request from=20 ahead=8
[browse] t=15.919 row=2 loaded from=20 count=40 ms=517 total=60 next=- left=9 col=13
```

- `play prepare` 後 8 ms 印 `loader drop stale rows=1`。
- `row waits` 只有 2 行（排 0、1）。排 2 的舊請求沒有執行。
- 回首頁後焦點到排 2，排 2 再送 1 次請求並到達。

### 沒有換頁（對照，延遲同「換頁」）

- 排完 3 排後不做其他操作。
- 排 2 在名額空出後開始執行：`row waits 3000 ms at 9.952s`，t=13.280 `row=2 loaded ... ms=6285`。`loader drop stale` 0 行。REQ-BRW-013 (4) 的行為不變。

## 其他

- 開詳細頁不算離開選片畫面。打開影集的詳細頁時，排 2 的請求照常在名額空出後執行（`row waits ... at 9.904s`）。
- 切設定檔後焦點到 `row=11`，前 1 個 main 也一樣，和本任務無關。

## 原始資料

- qa scratchpad 的 `ls/` 下的腳本與 `ls/logs/`（本機，沒有 commit）。

## v0.6.0-rc.1 重測

- **版本：** v0.6.0-rc.1（`ac350aa67`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `cfbbd0cc7c7c384a`）
- **判定：** PASS
- **日期：** 2026-12-21 10:31:50～10:32:30
- **執行環境：**
  - 每次用新的暫時 `HOME` 與 4 個 `XDG_*`。
  - 加主 tree 的 `tools/headless.sh`，設 `OMNIPLAY_NO_AUDIO=1` 與 `NFVIEW_UI_LAYOUT=1`，加 `timeout 90`。
  - 指令是 `browse --fake tests/fixtures/browse`，假資料取自 `ac350aa67`。只用假資料，沒有送服務的請求。
  - 延遲：`NFVIEW_INJECT_NET_DELAY=0:5000:3000:catalog.netflix`（和 main 的「換頁」相同）。
  - 共用的操作和 main 相同：`1:key=enter`。t=6.00 起每 30 ms 按 1 個鍵，排 0、1、2 各按右鍵 11 次，排之間按下鍵。
  - 負載（1 分鐘平均）11.99、8.80。

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| 1. 單元測試 | PASS | 引用 rc 的 `cargo test`（`docs/releases/v0.6.0-rc.1.log`）：`browse::tests::stale_rows_dropped_at_page_switch`、`stale_rows_dropped_at_profile_switch`、`stale_rows_dropped_when_leaving`、`loader_current_not_queued`、`queued_suffix_from_loader`、`prefetch_two_requests_at_once` 都是 ok。lib `925 passed; 0 failed; 4 ignored` |
| 2. 換頁 | PASS | 見下方「換頁」。結果和 main 相同 |
| 沒有換頁（對照） | PASS | 見下方「沒有換頁」。結果和 main 相同 |
| 切設定檔（補充） | 引用 main | main 上 PASS。rc 沒有重做 |
| 離開選片畫面（補充） | 引用 main | main 上 PASS。rc 沒有重做 |
| ` queued` 字尾 | PASS | 2 次執行的排 2 都是 `row=2 request from=20 ahead=9 queued`。排 0、1 沒有字尾 |
| log | PASS | 2 次執行的結束碼都是 0，`panic` 0 行 |

### 換頁

- t=7.08 點「節目」（`tap=150,40`，座標取自 `[ui] layout bar` 的 `shows@118,18,64,44`）。t=11 點「首頁」（`tap=80,40`），t=12、12.5 下鍵，t=13 右鍵，t=17 按 `q`。

```
[browse] t=6.282 row=0 request from=20 ahead=9
[netdelay] catalog.netflix row waits 3000 ms at 6.383s
[browse] t=6.633 row=1 request from=20 ahead=9
[netdelay] catalog.netflix row waits 3000 ms at 6.733s
[browse] t=6.999 row=2 request from=20 ahead=9 queued
[browse] t=7.133 nav=shows via=click
[browse] t=7.133 page=shows open services=netflix,disney
[browse] t=7.133 loader drop stale rows=1
[browse] t=9.783 row=0 loaded from=20 count=6 ms=3500 total=26 next=- left=7 col=11
[browse] t=10.134 row=1 loaded from=20 count=45 ms=3501 total=65 next=65 left=7 col=11
[browse] t=11.050 nav=home via=click
[browse] t=11.050 page=home shown
[browse] t=12.500 row=2 request from=20 ahead=8
[netdelay] catalog.netflix row waits 3000 ms at 12.600s
[browse] t=16.001 row=2 loaded from=20 count=40 ms=3500 total=60 next=- left=8 col=12
[browse] t=17.000 quit via=Q
```

- 換頁的同一時間印 `loader drop stale rows=1`。
- 排 0、1 回來後，到回首頁前沒有第 3 行 `row waits`。排 2 的舊請求沒有執行。
- 回首頁後焦點移到排 2，排 2 再送 1 次請求並到達。

### 沒有換頁（對照）

- 排完 3 排後不做其他操作，t=18 按 `q`。
- 排 2 在名額空出後開始執行：`row waits 3000 ms at 9.889s`，`t=13.282 row=2 loaded from=20 count=40 ms=6285`。`loader drop stale` 0 行。
