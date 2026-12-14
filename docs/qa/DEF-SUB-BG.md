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

## 原始資料

`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/sbg/`（本機，沒有 commit）。腳本是同一目錄上一層的 `sbg.sh`。
