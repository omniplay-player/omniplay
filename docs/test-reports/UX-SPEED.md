# 測試報告：UX-SPEED

- **Issue／PR：** issue #329，PR #330（head `b9983f7`）
- **Review：** PASS（issue #329 lead 留言）
- **合併 commit：** `ae86b2b8`（`tools/issue.py merge 330`）
- **版號線：** v0.5.0
- **日期：** 2026-12-17

## 改動檔案（合併 commit 相對 main）

```
 .github/workflows/build.yml |   4 +-
 build.rs                    |   7 +-
 docs/usage.md               |  26 ++-
 src/atempo.rs               | 451 ++++++++++++++++++++++++++++++++++++++++++++
 src/audio.rs                | 318 +++++++++++++++++++++++++++----
 src/engine.rs               | 122 ++++++++++--
 src/lib.rs                  |   1 +
 src/player_bar.rs           |  48 ++++-
 src/player_menu.rs          | 101 ++++++++--
 src/theme.rs                |   2 +
 src/ui.rs                   |   6 +-
```

控制列加上播放速度選單，有 5 種速度：0.5、0.75、1、1.25、1.5 倍。音訊用 libavfilter 的 `atempo` 改變速度，音高不變。1 倍時不建濾鏡。濾鏡處理解碼後的音訊，資料只留在本程序的記憶體。`build.yml` 與 `build.rs` 只加上 libavfilter，沒有 secret 與 URL。

## 檢查程序

1. 合併前確認 PR head 是 `b9983f7`，分支的基底是新歷史（`c895a66` 是它的祖先）。`git merge-tree` 對 main 沒有衝突。
2. 合併前確認 `git log origin/main..main` 的作者都是 `wusung`。
3. 合併經 `tools/lowload.sh --max 99 --hold 1` 取得 `nfperf.lock` 後執行，再執行 `tools/issue.py merge 330`。
4. 從 `../wt/platform-merge` 複製執行檔。它的 `src`、`tests`、`Cargo.*`、`build.rs` 和合併 commit 相同。
5. 在 platform-merge 執行 `cargo test --release --locked --lib atempo::tests::pitch_kept_length_scaled -- --nocapture`，讀頻率與長度。
6. 用新執行檔執行 `test-play 64`，用 PR 的按鍵腳本換 5 種速度。指令加主 tree 的 `tools/headless.sh`，設 `NFVIEW_UI_LAYOUT=1` 與 `NFVIEW_AUDIO_STATS=1`，用暫時的 `HOME` 與 3 個 XDG 變數：
   `13:key=s;13.4:key=arrowup;13.8:key=arrowup;14.2:shot=speed-menu.png;14.6:key=enter;24.6:key=s;25.0:key=arrowdown;25.4:key=enter;35.4:key=s;35.8:key=arrowdown;36.2:key=arrowdown;36.6:key=enter;46.6:key=s;47.0:key=arrowdown;47.4:key=enter`
7. 用 `tools/regress.sh` 比較新執行檔與前次結果（UX-MYLIST 合併後）。

只播 Sintel。platform 沒有送服務的請求。

## 結果

| 驗收條件 | 指令或步驟 | 結果 |
|---|---|---|
| 1. 速度和選擇相同 | `test-play 64`（第 2 次） | `pick 0.5` → `[player] speed=0.5`，`pick 0.75` → `speed=0.75`，`pick 1.25` → `speed=1.25`，`pick 1.5` → `speed=1.5`。結束碼 0 |
| 1. 同步誤差 | 同上 | `max\|err\|=41.5ms`，`p95\|err\|=18.9ms`，小於 50 ms。`dropped=6 (0.36%)`，沒有 `video late` |
| 1. 時間增加量 | 同上，計算見下表 | 5 種速度的誤差都在 1.3% 以內，小於 5% |
| 2. 音高不變 | `pitch_kept_length_scaled` | 0.5 倍：`hz=1000.0`（誤差 0.000%），長度誤差 0.287%。1.5 倍：`hz=1000.0`（誤差 0.000%），長度誤差 0.013% |
| 3. 1 倍不經過濾鏡 | `normal_speed_passes_through` 與 regress | 單元測試 ok。regress 的 `audio.samples=938`、`audio.peak=0.925`、`audio.rms=0.0372` 都是 PASS |
| 4. 截圖 | 第 6 步的 `speed-menu.png` | 選單在速度按鈕上方，標題「播放速度」，5 項「0.5 倍」到「1.5 倍」。「1 倍」有勾號，「0.5 倍」反白。右邊按鈕由左到右是音軌與字幕、播放速度、全螢幕。只有文字與中性圖示 |
| 5. build、test、clippy | `tools/issue.py merge 330`（platform-merge） | 都通過。lib 803 passed，4 ignored，0 failed（前次 796，多 7 個新測試）。`omniplay` 執行檔 24 passed。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-330.log` |
| 5. regress | `tools/regress.sh --bin <新> --base <前次>` | `summary pass=16 diff=0`。`load_max` 是 69.27 |
| 5. PR 的 Actions | `gh pr checks 330` | `linux` pass（3m5s），`windows` pass（1m25s） |
| 合併與 push | 同條件 5 | `MERGED PR #330 (UX-SPEED) as ae86b2b8; pushed main`。作者都是 `wusung` |
| 執行檔大小 | `ls -l` | 前次 31067904 bytes，改後 31108640 bytes，多 40736 bytes |

時間增加量（第 2 次執行）。`pos` 是內容時間，`play` 是實際時間，取自相鄰 2 行 `[player] speed=`。1.5 倍用換速後的 `[audio] stats`，這行每 1 秒實際時間印 1 次：

| 速度 | 計算 | 結果 | 誤差 |
|---|---|---|---|
| 1 | 8.163 / 8.187 | 0.9971 | 0.3% |
| 0.5 | (13.634 − 8.163) / (18.989 − 8.187) = 5.471 / 10.802 | 0.5065 | 1.3% |
| 0.75 | (21.991 − 13.634) / (30.186 − 18.989) = 8.357 / 11.197 | 0.7464 | 0.5% |
| 1.25 | (35.414 − 21.991) / (40.986 − 30.186) = 13.423 / 10.800 | 1.2429 | 0.6% |
| 1.5 | 22 個 1 秒間隔，每秒增加 1.497 到 1.503 | 1.5000 | 0.0% |

截圖在 platform 的 scratchpad：`speed-menu.png`。

## 第 1 次執行的同步誤差

第 1 次 `test-play 64` 沒有取得 `nfperf.lock`，系統負載是 53.06。結果是 `max|err|=279.2ms`，`dropped=44 (2.64%)`。log 有 3 行 `video late ... (rebuffering)`，時間是 20.487 秒、20.492 秒、33.567 秒。這 3 次影片解碼趕不上，時鐘停下等畫面，和換速的時間點不同。

第 2 次經 `tools/lowload.sh --max 99 --hold 1` 取得鎖後執行，負載是 53.85 到 63.99。結果是 `max|err|=41.5ms`，沒有 `video late`。依決定 79，判定用第 2 次的結果。qa 實測時，請在低負載下確認同步誤差。

## 其他

- swe-171 的 scratchpad 有 `target/`、`target-base/`、`target-win/`（約 3.6 GB）與執行檔，platform 已刪除。
