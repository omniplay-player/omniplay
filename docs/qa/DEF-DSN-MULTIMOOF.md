# qa 報告：DEF-DSN-MULTIMOOF

- **Issue／PR：** issue #228，PR #235（合併 commit `62ad90a`）
- **版本：** qa 用 `git archive 62ad90a` 自己 build 的 `omniplay`。sha256 開頭 `776cd3c23a4a6967`，和 platform 放的 `~/.local/opt/omniplay-dev/62ad90a/omniplay` 相同。
- **日期：** 2026-12-16（18:54～19:30）
- **判定：** PASS（不用帳號的範圍）。Disney+ 真實串流的部分還沒做，等 DSN-ACCT-1 的播放。

## 測試條件

- 只用公開測試內容（Angel One、Sintel）與 `--fake`。沒有送 Netflix 或 Disney+ 的請求。
- 每次用新的暫時 `HOME` 與 `XDG_*`。開視窗的指令都加主 tree 的 `tools/headless.sh`。
- 量測經 `tools/lowload.sh --max 99 --hold 1`。

## 結果

| 驗收 | 操作 | 結果 |
|---|---|---|
| 5：`cargo test` | `cargo test --release --locked` | exit 0。lib 564 passed、4 ignored、0 failed（合併前 559 passed、3 ignored）。`omniplay` 執行檔 19 passed |
| 1：新增的測試 | 同上 | `multimoof_audio_two_groups`、`multimoof_in_small_chunks`、`multimoof_job_sends_every_group`、`multimoof_one_frag_per_moof`、`multimoof_single_group_and_dash_unchanged` 都是 ok |
| 2：整合測試 | lib 測試執行檔 `--ignored --exact engine::tests::multimoof_angel_hls`（經 `tools/headless.sh`） | `1 passed`。`video groups [100, 100, 100] of 1500 frames; audio groups [188, 187, 188]`。影片分段 3 是 `moofs=3`，其他分段是 `moofs=1`。`frames: shown=1500 dropped=0 (0.00%) span=60.50s avg_fps=24.78`。`load_max=23.76` |
| 3：回歸 | `test-hls cenc 60` | `frames: shown=1500 dropped=0 (0.00%) span=60.49s avg_fps=24.78`。`moofs=1` 30 行。`load_max=15.91` |
| 3：回歸 | `test-play 60` | `frames: shown=1440 dropped=0 (0.00%) span=60.49s avg_fps=23.79`。沒有 `moofs` 的行（DASH）。`load_max=16.39` |
| 4：REQ-MSV-061 | 用 REQ-MSV-061 的 2 個搜尋式搜尋所有 log | 0 個檔案 |
| `--fake` 的 Disney+ 播放 | 選片畫面選 Disney+ 的片子播放，再按 `Esc`，base（`c77e354`）與新版 | 2 版都 exit 0，`license released` 1 次。新版多 4 行 `moofs=`，另外多 1 行 M6 的 `services enabled=`。其他只差數字 |

`load_max` 偏高是本機有不屬於本專案的負載，依決定 79 採用。

## 說明

- 第 1 次執行 `test-hls` 與 `test-play` 時，qa 把 stdout 丟掉了，結束報告的 `frames:` 行在 stdout，所以沒有記到。qa 保留 stdout 再執行 1 次，數字如上表。

## 沒有驗證的項目

- Disney+ 真實串流的多組分段：預期 `avg_fps` 約 23.9，log 有 `moofs` 大於 1 的行。等使用者的試看結束，lead 發 Disney+ 租約後，在 DSN-ACCT-1 的播放（REQ-MSV-021 的 5 分鐘）與 DSN-SYNC-1 第 2、3 次確認，結果補進本報告。
- clippy、regress：qa 沒有重跑，以 platform 的結果為準（`docs/test-reports/DEF-DSN-MULTIMOOF.md`）。

## v0.4.0-rc.1 重測

- **版本：** v0.4.0-rc.1（`526e24b`）
- **執行檔：** `~/.local/bin/omniplay-rc`（`/home/foxdie/.local/opt/omniplay/v0.4.0-rc.1/omniplay`，sha256 開頭 `7948add908d8798e`）
- **判定：** PASS（不用帳號的範圍）。帳號實測的判定見本節末的「帳號實測」
- **日期：** 2026-12-17 00:37～00:45
- **執行環境：** 每次用新的暫時 `HOME` 與 `XDG_*`。開視窗的指令加主 tree 的 `tools/headless.sh`（聲音送到 null sink）。只用公開測試內容與 `--fake`。沒有經 `tools/lowload.sh`，load 從 `/proc/loadavg` 記錄。沒有送 Netflix 或 Disney+ 的請求。

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| 1 新增的測試、5 `cargo test` | PASS | rc 的 `cargo test --release --locked`（platform，`docs/releases/v0.4.0-rc.1.log`，`526e24b`）：lib 587 passed，0 failed，4 ignored。omniplay bin 19 passed。rc 沒有跑 clippy，clippy 以合併時 platform 的結果為準 |
| 2 整合測試 `multimoof_angel_hls` | PASS | rc 的 `cargo test --release --locked`（platform，`docs/releases/v0.4.0-rc.1.log`，`526e24b`）：lib 587 passed，0 failed，4 ignored。omniplay bin 19 passed。rc 沒有跑 clippy，clippy 以合併時 platform 的結果為準 |
| 3 回歸 `test-hls cenc 60`（有聲音） | PASS | 結束碼 0。`frames: shown=1500 dropped=0 (0.00%) span=60.49s avg_fps=24.78`。`moofs=1` 30 行。load 16.75。數字和 qa 在 main 的結果相同 |
| 3 回歸 `test-play 60` | PASS | 結束碼 0。`frames: shown=1441 dropped=0 (0.00%) span=60.51s avg_fps=23.80`。沒有 `moofs` 的行（DASH）。load 17.24。設 `OMNIPLAY_NO_AUDIO=1` |
| 4 REQ-MSV-061 | PASS | 本次所有 log 搜尋 `eyJ`、`Bearer <字>`、`hmac=`、`psid=`、`aid=`、`did=`：0 個檔 |
| `--fake` 的 Disney+ 播放 | PASS | 結束碼 0，`license released` 1 次。`moofs=` 4 行。160 行，和 qa 的 `62ad90a` 相同。去掉數字後只差 fixture 的路徑 1 行 |

說明：

- 第 1 次的 `test-hls cenc 60` 設了 `OMNIPLAY_NO_AUDIO=1`。Angel One 長 60.0 秒。沒有聲音時，時鐘在 59.960 秒到達串流結尾，畫面停在最後一格（REQ-PLAY-014），程式不結束。300 秒後 `timeout` 結束它（結束碼 124）。`moofs=1` 15 行。qa 在 main 的量測有聲音，所以第 2 次照 qa 的條件有聲音執行，結果如上表。

### 沒有重測的項目

- Disney+ 真實串流的多組分段（`moofs` 大於 1，`avg_fps` 約 23.9）：要 Disney+ 帳號與租約。
- clippy、regress：qa-2 的 rc regress：`summary pass=16 diff=0`，`load_max=35.45 lowload=1`（`--max 99 --hold 1`，`--base` 是 platform 的 m187 結果）

### 帳號實測

- **租約：** 第 2 段 `RC-v0.4.0-seg2`。Netflix 主租約到 01:49:06 歸還。Disney+ 主租約 01:27:12～02:31:03。
- **執行檔：** `omniplay-rc`（sha256 開頭 `7948add908d8798e`），經主 tree 的 `tools/headless.sh`。
- **其他程序：** 使用者的 `omniplay-dev browse`（PID 22373）全程執行中。照決定 107 第 6 項，不算佔用，沒有停止它。
- **記錄：** log 寫檔前過濾。片名、設定檔名稱、帳號資料只留在 qa 的 scratchpad。截圖寫完報告後刪除。
- **判定：** PASS

| 項目 | 判定 | 證據 |
|---|---|---|
| 多組分段（`moofs` 大於 1） | PASS | DSN-SYNC-1 第 2 次的影片分段：`moofs=1` 43、`moofs=2` 14、`moofs=3` 14、`moofs=4` 5、`moofs=5` 4、`moofs=6` 1。e 的片子：`moofs=11` 2、`moofs=12` 1 |
| `avg_fps` 約 23.9 | PASS | 第 2 次 `avg_fps=23.93`（303.07 秒，`dropped=0`）。第 3 次 `avg_fps=23.56`（66.78 秒，`dropped=1`） |
| 同步 | PASS | 第 2 次 checkpoint 60 個，`max|err|=2.8ms`。第 3 次 13 個，`max|err|=2.1ms` |
