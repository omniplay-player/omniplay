# DSN-SYNC-1：Disney+ 影音同步的量測步驟（交 qa）

triage，2026-12-16。根因的分析在 `docs/triage/DEF-DSN-STUTTER.md`。

## 1. 量什麼

| 項目 | 來源 | 精度 |
|---|---|---|
| 掉格數、顯示格數、平均 fps | 結束時的報告 `frames:` | 格 |
| 整段的同步：pts 減播放時鐘的平均、p95、最大 | 結束時的報告 `sync (pts - clock …)` | 0.1 ms。每顯示 1 格取 1 次 |
| 同步隨時間的變化 | `sync t=… pts-clock=…`，每 5 秒左右 1 行 → `sync.tsv` | 0.1 ms |
| 換 map 的位移 | `after EXT-X-DISCONTINUITY`、`first of region` 的行 | 1 ms |
| 切音軌 | `audio switch` 的行 | 1 ms |
| 輸出延遲 | `output latency … (cpal timestamp)`，與 `clock:` 行 | 0.1 ms |
| PipeWire 的設定 | `pw.tsv`：omniplay 到 `nfnull` 的節點的 `node.latency` 與回報的延遲，每 1 秒 1 次 | 1 秒取樣 |

限制：

- 這些數字是 engine 選出畫面時的值。畫面上傳、繪製、顯示的延遲量不到。DEF-DSN-STUTTER 第 6 節的量測合併後，加 `NFVIEW_AV_TRACE=1` 再跑 1 次。
- 聲音送到 `nfnull`，所以使用者裝置的延遲不在數字中。使用者用類比輸出，延遲小。
- 不錄畫面，不錄聲音。只記時間的數字。

## 2. 公開內容的驗證（triage 已做）

c77e354 的執行檔，Angel One（`test-hls cenc`），暫時的 `HOME` 與 `XDG_*`，load 15 到 19。

- 30 秒切到 fr：
  - `audio switch done at 29.440s: new track heard 1000 ms after the call`
  - `sync.tsv` 11 筆，`mean=-0.3ms max|err|=0.7ms`
  - `pw.tsv` 291 筆，`node.latency` 都是 `512/48000`
- 20 秒切到 fr，60 秒：
  - `frames: shown=1487 dropped=0 (0.00%)`
  - `sync (pts - clock, after 1 s): n=1462 mean=-0.5ms p95|err|=1.7ms max|err|=12.5ms`
- 注意 1：用 Ctrl-C 結束時，沒有結束報告。一定要用 `key=q` 結束（下面的步驟已經這樣做）。
- 注意 2：`test-hls` 的秒數大於片長時，播完後不會自己關閉。下面的步驟用 `key=q` 結束，不受影響。

## 3. 步驟（qa）

前提：lead 發 Disney+ 租約。版本 `~/.local/opt/omniplay-dev/c77e354/omniplay`。片子是 DEF-DSN-MULTIMAP 那一集，網址由 lead 給。

每次執行：

1. 設定變數：

   ```
   M=/home/foxdie/Projects/netflix-linux-poc/netflix-linux-poc
   BIN=/home/foxdie/.local/opt/omniplay-dev/c77e354/omniplay
   OUT=<這次的輸出目錄>
   ```

2. 開始取樣（背景）：`$M/docs/triage/DSN-SYNC-1/avsync.sh sample $OUT &`
3. 播放（用主 tree 的 headless.sh，命令照下表）：

   ```
   NFVIEW_UI_SCRIPT='<下表>' $M/tools/headless.sh $BIN play '<網址>' > $OUT/run.out 2> $OUT/run.err
   ```

4. 等取樣結束：`wait`
5. 摘要：`$M/docs/triage/DSN-SYNC-1/avsync.sh summary $OUT`
6. 確認 `run.err` 有 `license released`。
7. 下一次執行前，等 300 秒以上。

| 次 | `NFVIEW_UI_SCRIPT` | 內容 |
|---|---|---|
| 1 | `304:key=q` | 不切音軌，播約 300 秒 |
| 2 | `124:track=Korean;304:key=q` | 約 120 秒切到 Korean，再播約 180 秒 |
| 3（選做） | `8:seek=2495;68:key=q` | 跳到第 1 個 map 結束前，經過第 2 到 5 個 map，量換 map 的位移 |

- 腳本的秒數是視窗開啟後的牆上時間。播放約在第 4 秒開始，所以多加 4 秒。
- `track=` 要用音訊選單上的名稱，例如 `Korean`。
- 字幕用設定檔的預設值（使用者是 zh-Hant），3 次相同。
- 不開 `browse`。

## 4. 回報

貼到 `docs/qa/DSN-SYNC-1.md`：

- 每次的 `summary.txt` 全文。
- 每次的 `sync.tsv` 全文（只有時間與毫秒數）。
- 第 3 次：所有 `after EXT-X-DISCONTINUITY` 與 `first of region` 的行。

貼出前，對要貼的檔案執行 `rg 'eyJ|Bearer|hmac=|psid=|aid=|did=|@'`。0 筆才可以貼。不貼 `run.err` 全文。

## 5. 判讀（triage 收到後做）

| 結果 | 判斷 |
|---|---|
| `dropped` 超過 1%，或有 `video late` | 解碼或選格跟不上。比較公開內容的 0% |
| `sync.tsv` 的值隨時間變大（例如每 100 秒多 10 ms 以上） | 時鐘或時間軸累積誤差 |
| 換 map 或切音軌之後，值改變 20 ms 以上 | 位移的算法有誤 |
| 上面都正常，使用者仍看到不同步 | 選出畫面之後的延遲。要 DEF-DSN-STUTTER 第 6 節的量測 |
