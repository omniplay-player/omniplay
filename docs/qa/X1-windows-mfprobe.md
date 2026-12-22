# qa 報告：X1-windows-mfprobe

- **Issue：** #447（PR #448）
- **合併 commit：** `53397454`（0.8.0）
- **執行檔：** main `53397454` 用 `git archive` 取出後 build，31974048 bytes。platform 的執行檔是 31974032 bytes。差 16 bytes 的原因：取出的原始碼沒有 `.git`，`--version` 印 `omniplay 0.1.0 (unknown)`。
- **日期：** 2026-12-22
- **方式：** issue #447 的驗收 1～4。Linux 上執行與讀原始碼。REQ-XPL-031 的 winni 實測（T2）引用 issue #447 的 lead 紀錄，qa 沒有在 winni 執行。
- **執行環境：** 每次用新的暫時 `HOME` 與 4 個 `XDG_*`。開視窗的指令加主 tree 的 `tools/headless.sh`。沒有送服務的請求。

## 結果：PASS

| 條件 | log 或步驟 | 結果 |
|---|---|---|
| 1. Windows 建置 | PR #448 的 `windows` check pass（5m53s）。main `53397454` 的 Actions run 51047148593：`windows` success，artifact 有 `omniplay.exe`（23575552 bytes，PE32+ x86-64） | PASS |
| 2. Linux 的 build、test、clippy | 引用 `docs/test-reports/.merge-PR-448.log`：`1069 passed; 0 failed; 4 ignored`，另一組 `27 passed`。基底是 1058＋26 | PASS |
| 3 (1) 禁用的 API | `rg 'TransferVideoFrame\|IMFSourceReader\|PERSISTENT' src` 是 0 筆。`omniplay.exe` 的字串沒有 `TransferVideoFrame` | PASS |
| 3 (2) challenge 與 license | `mfplay.rs` 只印長度：`[mfplay] challenge len=<n>`、`[mfplay] license len=<n>`（`mfdash::line_len`）。2 個變數只交給 `license_request`、`post_license` 與 `Update`。`src/platform/windows/` 與 `mfprobe.rs` 沒有 `fs::write`、`File::create`、`write_all`。唯一的檔案操作是第 329 行的 `create_dir_all`，建立 CDM 的儲存資料夾 | PASS |
| 3 (3) 音訊不經過本程序 | `mfplay.rs` 沒有 `cpal`。音訊段交給 Media Engine 的來源。工作階段只用 `MF_MEDIAKEYSESSION_TYPE_TEMPORARY`（第 309、577 行）。輸出保護用 `MF_MEDIA_ENGINE_OPM_HWND`（第 626 行），沒有指定 HDCP 等級 | PASS |
| 4. Linux 的單元測試 | 引用 `.merge-PR-448.log`：`platform::windows::mfdash::tests` 11 個與 `commands::mfprobe::tests::args` 都是 ok | PASS |
| Linux 上的指令 | `mfprobe 20`：印「此平台不支援」，結束碼 1。`mfprobe 5`：印 `Error: usage: omniplay mfprobe [secs >= 11] [--sl 2000\|3000]`，結束碼 1。`--help` 有 `mfprobe [secs] [--sl 2000\|3000]` | PASS |
| REQ-XPL-031 的 winni 實測（T2） | 依 issue #447 的 lead 紀錄：`--sl 2000` 有 `license ok level=SL2000`、`size=1927x860`、`60 s done`。使用者看完 60 秒，有畫面、有聲音。見下方「T2（winni）」 | PASS（SL2000） |

## T2（winni）

qa 沒有在 winni 執行。本節引用 issue #447 的 2 則 lead 留言（2026-12-22 06:56 與 10:30 UTC）。

- **執行檔：** Actions run 50991923848 的 artifact `omniplay-windows`。sha256 開頭 `22618a82`，`--version` 印 `omniplay 0.1.0 (80307d7f)`。
- **連線：** 只連 `test.playready.microsoft.com`。

| 執行 | 結束碼 | license | 播放 |
|---|---|---|---|
| 預設（先試 `.3000`，robustness 3000） | 1 | `challenge len=23646`，`license len=7288`，`license ok level=SL3000` | 失敗：`engine error 4 code=0x8004B821`。沒有 swapchain shown 與 playing |
| `--sl 2000` | 0 | `challenge len=26958`，`license len=15663`，`license ok level=SL2000` | swapchain shown 2 次，playing，`size=1927x860`，`60 s done` |

- **使用者目視：** 使用者在 winni 執行 `mfprobe 60 --sl 2000`，看完 60 秒，有畫面、有聲音。
- **lead 的判定：** REQ-XPL-031 第 1～4 條符合，T2 通過（SL2000）。
- 寬度是 1927，不是 MPD 的 1920。照實記下。

T2 的執行檔和合併 commit 的關係：

- 本機找不到 `80307d7f`。lead 說明 run 50991923848 是 `pull_request` 事件，建置的是 PR 的 merge ref，所以 `--version` 印 `80307d7f`。這個 merge ref 現在已經不存在（`git fetch origin pull/448/merge` 找不到）。
- 改用 PR #448 的 head `61cc9240` 比較。run 50991923848 的 `headSha` 是 `61cc9240`。`61cc9240` 是 `53397454` 的祖先。
- `git diff 61cc9240 53397454 -- src/platform/windows src/platform/windows.rs src/bin/omniplay/commands/mfprobe.rs` 沒有差別。
- 2 者在 `src` 的差別只有 6 個檔：`browse.rs`、`browse_details.rs`、`browse_similar.rs`、`catalog.rs`、`disney_catalog.rs`、`theme.rs`。這些是同期合併的詳細頁與 Disney+ 任務，不是 mfprobe 的程式碼。

已知問題（不擋本任務）：

- SL3000：系統收下 license，Media Engine 回 MEDIA_ERR 4，錯誤碼 `0x8004B821`。原因還沒查。lead 把這一項移到 X1-windows-play。

## v0.8.0-rc.1 確認

- **版本：** v0.8.0-rc.1（`9c0ecc6a`）
- **判定：** PASS（引用 T2）
- **日期：** 2026-12-22 21:25
- **方式：** `handoff/RC-v0.8.0-pm.md` 第 3 節。qa 沒有在 winni 執行。

| 項目 | 結果 |
|---|---|
| Windows 的程式碼 | `git diff 53397454 9c0ecc6a -- src/platform/windows src/platform/windows.rs src/bin/omniplay/commands/mfprobe.rs` 沒有差別。`.github` 也沒有差別 |
| rc.1 的 Windows 建置 | main `9c0ecc6a` 的 Actions run 51066909603（`push`）：`linux` 與 `windows` 都是 success |
| artifact | `omniplay-windows` 的 `omniplay.exe` 23554048 bytes，sha256 開頭 `32664fc2496d5639`。`file` 判定是 `PE32+ executable for MS Windows 6.00 (console), x86-64`。檔內的版本字串是 `omniplay 0.1.0 (9c0ecc6a)` |
| REQ-XPL-031（T2） | 程式碼沒有差別，引用上方 T2 的結果（SL2000） |

- SL3000 的播放失敗（`0x8004B821`）不在本任務，已移到 X1-windows-play。
