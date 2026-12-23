# qa 報告：UX-WIN-CDM-ERROR

- **Issue：** #457（PR #460）
- **合併 commit：** `33c61dff`（0.10.0 候補）
- **執行檔：** main `33c61dff` 用 `git archive` 取出後 build，32476040 bytes。platform 的執行檔是 32476016 bytes，差 24 bytes，原因沒有查。比較用的舊版是 v0.9.0（`bda335d7`，`~/.local/bin/omniplay-rc`）。
- **日期：** 2026-12-23
- **方式：** REQ-XPL-030 (7a)～(7e) 與 issue #457 的驗收條件。Linux 上能做的部分由 qa 實測與讀原始碼。(7a)～(7d) 是 Windows 的畫面與結束碼，由 home 的 win-lead 實機驗收（決定 150），qa 引用結果。
- **執行環境：** 每次用新的暫時 `HOME` 與 4 個 `XDG_*`。開視窗的指令加主 tree 的 `tools/headless.sh`。設 `OMNIPLAY_NO_AUDIO=1`。只用假資料與公開測試內容，沒有送服務的請求，沒有用租約。

## 結果：PASS（Linux 範圍與 home 實機）

| 條件 | log 或步驟 | 結果 |
|---|---|---|
| (7e) browse 的播放路徑不結束程式 | 見下方「原始碼檢查」 | PASS |
| (7e) 單元測試 | `.merge-PR-460.log`：`cdm::tests::no_cdm_text_and_check`、`platform::windows::tests::no_cdm_error` 都是 ok | PASS |
| build、test、clippy | `.merge-PR-460.log`：`1100 passed; 0 failed; 4 ignored`，另一組 `29 passed`。前次 1098＋29 | PASS |
| Linux 版不變：`test-play 20` | 見下表。2 個執行檔的結束碼都是 0，`panic` 0 行 | PASS |
| Linux 版不變：`browse --fake` 播放 | 見下方 | PASS |
| Windows 建置 | main `33c61dff` 的 Actions run 51217585479（`push`）：`linux` 與 `windows` 都是 success | PASS |
| Windows 執行檔的內容 | 見下方 | PASS |
| (7a)～(7d) Windows 實機 | 見下方「home 實機驗收」 | PASS |

`test-play 20`（Sintel）：

| 項目 | 本版 `33c61dff` | v0.9.0 `bda335d7` |
|---|---|---|
| 影片 | `[video] path=cdm scheme=cenc segment=1 1920x818` | 相同 |
| 畫格 | `frames: shown=481 dropped=0 (0.00%) span=20.51s avg_fps=23.40` | `avg_fps=23.41`，其他相同 |
| 同步 | `n=457 mean=-0.6ms p95\|err\|=1.0ms max\|err\|=16.2ms` | `n=457 mean=-0.7ms p95\|err\|=1.2ms max\|err\|=13.7ms` |
| CDM | `nonmono=0 decode_errors=0` | 相同 |
| license | `license end (no-auth proxy: no release request)` | 相同 |

`browse --fake` 播放（1280x720）：

- 步驟：搜尋「選集測試電影」，開詳細頁。按 `Enter` 播放。按 `Esc` 3 次，再按 `Q`。

- 2 個執行檔的 log 相同：
  - `play request id=89801`，`[video] path=cdm scheme=cenc`。
  - `play end id=89801 via=Esc license released`。
  - 之後依序是 `page=details back from play`、`page=search back`、`page=home back`，最後 `quit via=Q`。
- 結束碼都是 0。`panic`、`unknown action`、`script: bad` 都是 0 行。

## 原始碼檢查（`33c61dff`）

- `cdm::Cdm::load` 在 Windows 建置回傳 `NoCdm` 錯誤（`src/cdm.rs` 第 319、320 行）。這裡沒有結束程式。
- 播放器的 CDM 執行緒是 `engine.rs` 的 `cdm_main`（第 2864 行）。它在第 2894 行呼叫 `Cdm::load`，失敗時呼叫 `sh.fail(cdm::load_failed(&e))`，把錯誤交給播放器的錯誤畫面。
  - `load_failed` 遇到 `NoCdm` 時，畫面文字是 `NO_CDM_SCREEN`：「此平台不能播放這個內容：Windows 版沒有 Widevine CDM 的播放路徑。按 Esc 返回。」
- 結束程式的 `platform::windows::no_cdm()`（`std::process::exit(1)`）只經過 `cdm::load_or_exit` 與 `cdm::check_or_exit` 呼叫。
  - 呼叫它們的只有 `test_audio`、`test_video`、`test_hls`、`test_play`、`test_seek` 這 5 個指令。
  - `engine.rs` 與 `browse` 都沒有呼叫。
- `commands/browse.rs` 第 84 行的 `std::process::exit(1)` 是 Windows 不支援的模式（沒有 `--fake`）。它在 CDM 之前，不在本任務的範圍。

## Windows 執行檔

- Actions run 51217585479 的 artifact `omniplay-windows`：`omniplay.exe` 23998976 bytes，sha256 開頭 `3283a48e588f2d61`。
- `file` 判定是 `PE32+ executable for MS Windows 6.00 (console), x86-64`。
- 檔內有版本字串 `omniplay 0.1.0 (33c61dff)`，也有 `NO_CDM_SCREEN` 的文字（`strings -e S` 找到 1 處）。
- win-lead 在 home 驗收 (7a)～(7d) 時，建議用這個檔案。

## home 實機驗收（(7a)～(7d)）

- **來源：** win-lead 在 issue #457 的留言（2026-12-23），lead 轉達（`wt/lead-build/win-lead-2.md` 第 2 點）。qa 沒有操作 home，本節引用 win-lead 的紀錄。
- **電腦：** home，Windows 11 Pro 22H2，組建 22621.4387，RTX 3060 Ti（驅動 32.0.16.1088）。開始前閒置超過 30 分鐘。
- **執行檔：** Actions run 51217585479 的 `omniplay.exe`，sha256 開頭 `3283a48e588f2d61`，`--version` 印 `omniplay 0.1.0 (33c61dff)`。和上方「Windows 執行檔」的檔案相同。
- **假資料：** `33c61dff` 的 `tests/fixtures`（`git archive`，`core.autocrlf=false`）。`APPDATA` 與 `LOCALAPPDATA` 用暫時資料夾。
- **指令：** `omniplay.exe browse --fake tests\fixtures\browse 2> browse-err.txt`，設 `NFVIEW_UI_LAYOUT=1` 與 `NFVIEW_UI_SCRIPT`。
- **操作方式：** 按鍵與點按用 `NFVIEW_UI_SCRIPT` 在程式內部注入，沒有用實體鍵盤與滑鼠。截圖用 `shot=`，由 win-lead 逐張看過。
  - lead 認為 REQ 要驗的是程式的行為，不是輸入裝置，可以接受。
  - pm 接受注入輸入的結果，不要求真人再操作。

| 條件 | home 的紀錄 | 結果 |
|---|---|---|
| (7a) 從詳細頁播放（電影 81033） | 按下播放後 0.6 秒 `loading hide reason=error`。4 秒與 15 秒的截圖都是黑底、中央有錯誤文字。程序仍在 | PASS |
| (7b) `Esc` 2 次 | 第 1 次 `page=details back from play id=81033`。第 2 次 `page=home back`、`focus row=2 col=2`。播放前後的首頁截圖，焦點框與捲動位置相同 | PASS |
| (7c) 從主打區播放（81005） | 出現錯誤畫面。`Esc` 後 `page=home back from play`，焦點回到主打區的「播放」 | PASS |
| (7c) 從展開卡片的播放鍵播放（影集 81034，第 1 季第 4 集） | `card play id=81034`，出現錯誤畫面。`Esc` 回到選片畫面 | PASS |
| (7d) 連續失敗後仍可操作，`Q` 結束 | 共失敗 5 次。之後方向鍵移動焦點（`focus row=0 col=1`），按 `q` 結束，`exit=0` | PASS |

- stderr：`play prepare` 5 次。錯誤行 `[engine] 此平台不能播放這個內容：Windows 版沒有 Widevine CDM 的播放路徑。按 Esc 返回。` 5 行，每次播放 1 行。`panic` 0 行。
- 部分首頁截圖的右側或左下有展開的卡片。原因是腳本的 `hover=` 停在卡片上，不是本任務的缺陷。

## 其他

- 測試報告的 3 個 review 註記（Windows 的工具錯誤文字變成 `Error:`、`test-play` 的 `playback stopped`、結束碼都是 1）沒有在 Linux 上實測。

## v0.10.0-rc.1 重測

- **版本：** v0.10.0-rc.1（`0549f868`）
- **執行檔：** `~/.local/bin/omniplay-rc`（32514192 bytes，sha256 開頭 `196fb05448e000a6`，`--version` 印 `omniplay 0.1.0 (0549f868)`）
- **日期：** 2026-12-23 09:55
- **方式：** `handoff/RC-v0.10.0-pm.md` 第 2 節。
- **判定：** PASS。

| 項目 | 結果 |
|---|---|
| Linux：`browse --fake` 播放、`Esc`、`Q` | 步驟和上方相同。`play request id=89801`，`path=cdm scheme=cenc`，`play end … via=Esc license released`。之後依序是 `page=details back from play`、`page=search back`、`page=home back`，最後 `quit via=Q`。結束碼 0，`panic` 0 行 |
| Windows 錯誤畫面的程式 | `git diff 33c61dff 0549f868` 中，`src/cdm.rs`、`src/platform/windows.rs`、`src/engine.rs` 都沒有改動。`src/` 的改動只有 `browse.rs`、`browse_details.rs`（DEF-EPISODE-ROW-STALE）與 `mfprobe.rs`、`platform/windows/mfplay.rs`（X1-WIN-SL3000） |
| Windows (7a)～(7d) | 依上一列，引用上方「home 實機驗收」（commit `ddf34a7e`）。不需要 win-lead 重跑 |
| Windows 建置 | main `0549f868` 的 Actions run 51220841043：`linux` 與 `windows` 都是 success |
