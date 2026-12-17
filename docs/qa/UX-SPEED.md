# qa 報告：UX-SPEED

- **Issue：** #329（PR #330）
- **合併 commit：** `ae86b2b8`。執行檔：用 `git archive` 取出後 build，大小 31108640 bytes，和 platform 的報告相同。
- **日期：** 2026-12-17
- **方式：** REQ-UX-025，`test-play 64` 播 Sintel，依序用 1、0.5、0.75、1.25、1.5 倍，每種約 11 秒。只用按鍵（`S`、上下鍵、`Enter`），都在播放中換速。
  - 指令加主 tree 的 `tools/headless.sh`。用暫時的 `HOME` 與 3 個 XDG 變數，設 `NFVIEW_UI_LAYOUT=1` 與 `NFVIEW_AUDIO_STATS=1`。聲音送到 nfnull。
  - 低負載下執行（lead 在 #329 的要求）：`tools/lowload.sh --max 16 --hold 20`。結果 `load_start=14.10 load_end=13.30 load_max=14.31 lowload=1 waited=1140`。
  - 按鍵腳本：`13:key=s;13.4:key=arrowup;13.8:key=arrowup;14.6:key=enter;24.6:key=s;25.0:key=arrowdown;25.4:key=enter;35.4:key=s;35.8:key=arrowdown;36.2:key=arrowdown;36.6:key=enter;46.6:key=s;47.0:key=arrowdown;47.4:key=enter`

## 結果：PASS

| 項目 | 結果 |
|---|---|
| 速度和選擇相同 | `speed menu pick 0.5` → `[player] speed=0.5`，0.75、1.25、1.5 相同。選單開啟時標示 `current` 是目前的速度 |
| 同步誤差 | `p95\|err\|=14.6ms`，`max\|err\|=21.9ms`，小於 50 ms。`dropped=0 (0.00%)`，沒有 `video late` |
| 時間增加量 | 見下表，誤差都在 1.3% 以內，小於 5% |
| 換速時的空白 | 換速前後的 `[audio] stats` 都有聲音（`rms_src` -13.7 到 -35.8 dBFS），沒有低於 -60 dBFS 的秒 |
| log | 結束碼 0，`panic` 0 行 |

時間增加量。`pos` 是內容時間，`play` 是實際時間，取自相鄰 2 行 `[player] speed=`。1.5 倍取換速後的 `[audio] stats`（每 1 秒實際時間印 1 次，`t=` 是內容時間）：

| 速度 | 計算 | 結果 | 誤差 |
|---|---|---|---|
| 1 | 13.179 / 13.208 | 0.9978 | 0.2% |
| 0.5 | (18.652 − 13.179) / (24.017 − 13.208) = 5.473 / 10.809 | 0.5063 | 1.3% |
| 0.75 | (27.010 − 18.652) / (35.217 − 24.017) = 8.358 / 11.200 | 0.7463 | 0.5% |
| 1.25 | (40.411 − 27.010) / (46.008 − 35.217) = 13.401 / 10.791 | 1.2419 | 0.6% |
| 1.5 | `t=41.034` 到 `t=66.534`，17 個 1 秒間隔，每個都是 1.500 | 1.5000 | 0.0% |

- 0.5 倍期間，`[audio] stats` 的 `t=` 每秒增加 0.500。0.75 倍是 0.750，1.25 倍是 1.250，和速度相同。
- 音高不變與 1 倍不經過濾鏡（驗收 2、3）引用 platform 報告的單元測試與 regress，qa 沒有重做。

## 原始資料

- qa scratchpad 的 `spd/run.sh` 與 log（本機，沒有 commit）。
