# qa 報告：DEF-SUB-BG

- **Issue／PR：** issue #85，PR #87（合併 commit `6b354b7`）
- **版本：** main `bc9b8da`（含 `6b354b7`，之後只改文件）。執行檔 `./target/release/nfview`，18:31:39 build。不是 rc（v0.3.0）。
- **日期：** 2026-12-14 18:34～18:45
- **執行環境：** 主 tree 的 `tools/headless.sh`，聲音送 `nfnull`。只用公開測試內容 Sintel。截圖是程式內截圖（`shot=`）。
- **結論：** PASS（REQ-PLAY-056 (1)～(6)）。另有 1 項觀察。

## 結果

量測用 `python3 tools/perf/sub_bg_measure.py`。每次都在同一個畫面取 2 張圖：開字幕 1 張，關字幕（`key=c`）1 張當底圖。量測區是底框內、字形以外的像素。

| 項目 | 結果 | 證據 |
|---|---|---|
| (1) 不帶參數 | PASS | `base=206.68 shot=206.68 diff=+0.00`（≤ 2） |
| (2) `--sub-bg-opacity 60` | PASS | `shot=82.83 ratio=0.4008`，`target=82.67 err=+0.16`（≤ 3） |
| (2) `NFVIEW_SUB_BG_OPACITY=60` | PASS | 和參數 60 相同：`ratio=0.4008 err=+0.16` |
| (3) 環境變數 60 加參數 0 | PASS | `diff=+0.00` |
| (4) `--sub-bg-opacity 150` | PASS | 1 行警告：`--sub-bg-opacity "150" is not an integer from 0 to 100; the subtitle box opacity is 0`。`diff=+0.00`，rc=0 |
| (4) `--sub-bg-opacity abc` | PASS | 1 行同樣格式的警告。`diff=+0.00`，rc=0 |
| (5) `play --fake`，不帶參數 | PASS | 108 s 的 en 字幕：`base=43.37 shot=43.37 diff=+0.00` |
| (5) `play --fake`，60 | PASS | `shot=17.47 ratio=0.4028`，`target=17.35 err=+0.12` |
| (5) 瀏覽播放，不帶參數 | PASS | 約 113 s 的 en 字幕：`base=19.58 shot=19.58 diff=+0.00` |
| (5) 瀏覽播放，60 | PASS | `shot=6.52 ratio=0.4072`，`target=6.40 err=+0.12` |
| (6) REQ-PLAY-054 回歸 | PASS | 6 張截圖（1、4、6、9、11、14 s）：中文字形完整，沒有方框。斜體、粗體、斜體中的粗斜體都正確。`line:5%` 在畫面上方，`position:10%` 靠左。沒有底框，白字有黑色陰影 |

- 每次執行都 rc=0，沒有 panic。
- 瀏覽播放的腳本沒有 `seek=` 動作（第 1 次執行印 `script: unknown action seek=108`，沒有字幕，不採用）。第 2 次改成暫停後按 5 次右方向鍵，跳到約 113 s 的字幕。
- 瀏覽播放的 2 次停在不同畫面（113.125 s 與 112.958 s），底圖都很暗（19.58、16.01）。比例仍在誤差內。

## 觀察

- 不透明度 0 時，白字在雪地等亮的畫面上不易看清楚。例如 11 s 的頂端字幕在白色雪地上。這是需求的預設值（全透明），不是缺陷。是否要調整預設值，請 pm 判斷。

## 0.3.0 rc 套件追加項目（2026-12-14）

### REQ-PLAY-056 (5) CPU（只記錄）

- **執行檔：** 主 tree `./target/release/nfview`（`d2b2fce`，18:38:14 build，含 `6b354b7`）
- **方法：** `NFVIEW_SUB_LANG=en`，`play --fake`，第 1 秒 `seek=100`，第 80 秒 `key=q`。啟動後 12 s 開始量 60 s（`tools/measure.sh '^\./target/release/nfview play --fake' 60`）。每次都經 `tools/lowload.sh --max 4`。
- 2 次都和 Netflix 播放錯開。最後一次 Netflix 播放在 19:14:45 結束。

| 不透明度 | 時間 | load（開始／結束／最大） | 結果 |
|---|---|---|---|
| 0 | 結束於 20:05:20 | 3.20／2.83／3.20 | `cpu_avg=29.0% cpu_max=50.1% pss_avg=339MiB pss_max=343MiB`，`partial=0`。`dropped=0 (0.00%)`，`p95\|err\|=0.6ms`，rc=0 |
| 60 | 結束於 20:13:04 | 3.56／3.40／3.75 | `cpu_avg=29.0% cpu_max=48.0% pss_avg=343MiB pss_max=347MiB`，`partial=0`。`dropped=0 (0.00%)`，`p95\|err\|=0.6ms`，rc=0 |

- 2 種不透明度的 `cpu_avg` 相同（29.0%）。

### Netflix 播放時拒絕 `shot=`

- **結果：** PASS。pm 判定確認後，這一項從 0.3.0 rc 套件移除（`b6c19b9`）。
- **執行檔：** 主 tree `./target/release/nfview`（`a3cdfc0`，含 `6b354b7`）。`RC-v0.2.0` 租約內，經 `tools/nflease.py run --`，片名 81205851。
- **時間：** 19:07:54～19:08:16。
- 截圖路徑放在 qa 先建好的空目錄，權限 500。執行前後目錄內都是 0 個檔案。
- log：`[ui] t=10.001 shot refused: not test content`。寫檔錯誤 0 筆，`shot saved` 0 筆。
- 結束時 `license released`，結束碼 0。cookie、token 與帶 query 的網址都是 0 筆。

## 原始資料

`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/sbg/`（本機，沒有 commit）。腳本是同一目錄上一層的 `sbg.sh`。CPU 量測在上一層的 `sbgcpu/`，Netflix 拒絕的 log 是上一層的 `nfs.log`。

## v0.3.0-rc.1 重測

- **版本：** v0.3.0-rc.1（`fff5da5`）
- **執行檔：** `~/.local/bin/nfview-rc`（`/home/foxdie/.local/opt/nfplay/v0.3.0-rc.1/`）
- **執行環境：** 主 tree 的 `tools/headless.sh`，聲音送 `nfnull`。只用公開測試內容與假資料。
- **日期：** 2026-12-14 23:08～2026-12-15 00:2x
- **結論：** PASS（REQ-PLAY-056 (1)～(6)）。CPU 只記錄。

| 項目 | 結果 | 證據 |
|---|---|---|
| (1) 不帶參數 | PASS | `base=206.68 shot=206.68 diff=+0.00` |
| (2) `--sub-bg-opacity 60` | PASS | `ratio=0.4008`，`err=+0.16` |
| (2) `NFVIEW_SUB_BG_OPACITY=60` | PASS | `ratio=0.4008`，`err=+0.16` |
| (3) 環境變數 60 加參數 0 | PASS | `diff=+0.00` |
| (4) `150`、`abc` | PASS | 各 1 行警告，`diff=+0.00`，rc=0 |
| (5) `play --fake` | PASS | 不帶參數 `diff=+0.00`。60：`ratio=0.4028 err=+0.12` |
| (5) 瀏覽播放 | PASS | 不帶參數 `base=20.49 shot=20.49 diff=+0.00`。60：`ratio=0.4060 err=+0.12` |
| (6) REQ-PLAY-054 回歸 | PASS | 6 張截圖（1、4、6、9、11、14 s）和 main 相同：中文完整、斜體與粗體正確、上方與靠左的位置正確、沒有底框 |

- 每次執行都 rc=0，沒有 panic。
- 瀏覽播放第 1 次用了 `seek=`（瀏覽模式不支援），沒有字幕，不採用。重跑改用暫停後按 5 次右方向鍵。

CPU（只記錄，方法和上方相同，每次經 `tools/lowload.sh --max 4`）：

| 不透明度 | load（開始／結束／最大） | lowload | 結果 |
|---|---|---|---|
| 0 | 2.91／3.23／3.37 | 1 | `cpu_avg=30.0% cpu_max=46.9% pss_avg=265MiB`，`partial=0`，rc=0 |
| 60（第 1 次） | 3.90／3.59／4.16 | 0 | `cpu_avg=29.5% cpu_max=48.1% pss_avg=336MiB`，rc=0 |
| 60（第 2 次） | 3.93／4.43／4.82 | 0 | `cpu_avg=30.6% cpu_max=49.3% pss_avg=323MiB`，`dropped=0 (0.00%)`，rc=0 |

- 不透明度 60 的 2 次都是 `lowload=0`，負載來自其他角色。CPU 只記錄，所以不再重跑。數值和 0 相差 1 個百分點以內。

原始資料：`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/rc030/sbg/`、`sbgb/`、`sbgcpu/`、`sbgcpu2/`（本機，沒有 commit）。
