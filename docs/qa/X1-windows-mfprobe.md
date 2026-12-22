# qa 報告：X1-windows-mfprobe

- **Issue：** #447（PR #448）
- **合併 commit：** `53397454`（0.8.0）
- **執行檔：** main `53397454` 用 `git archive` 取出後 build，31974048 bytes。platform 的執行檔是 31974032 bytes。差 16 bytes 的原因：取出的原始碼沒有 `.git`，`--version` 印 `omniplay 0.1.0 (unknown)`。
- **日期：** 2026-12-22
- **方式：** issue #447 的驗收 1～4。Linux 上執行與讀原始碼。REQ-XPL-031 的 winni 實測由 lead 安排。
- **執行環境：** 每次用新的暫時 `HOME` 與 4 個 `XDG_*`。開視窗的指令加主 tree 的 `tools/headless.sh`。沒有送服務的請求。

## 結果：PASS（Linux 上能驗證的範圍）

| 條件 | log 或步驟 | 結果 |
|---|---|---|
| 1. Windows 建置 | PR #448 的 `windows` check pass（5m53s）。main `53397454` 的 Actions run 51047148593：`windows` success，artifact 有 `omniplay.exe`（23575552 bytes，PE32+ x86-64） | PASS |
| 2. Linux 的 build、test、clippy | 引用 `docs/test-reports/.merge-PR-448.log`：`1069 passed; 0 failed; 4 ignored`，另一組 `27 passed`。基底是 1058＋26 | PASS |
| 3 (1) 禁用的 API | `rg 'TransferVideoFrame\|IMFSourceReader\|PERSISTENT' src` 是 0 筆。`omniplay.exe` 的字串沒有 `TransferVideoFrame` | PASS |
| 3 (2) challenge 與 license | `mfplay.rs` 只印長度：`[mfplay] challenge len=<n>`、`[mfplay] license len=<n>`（`mfdash::line_len`）。2 個變數只交給 `license_request`、`post_license` 與 `Update`。`src/platform/windows/` 與 `mfprobe.rs` 沒有 `fs::write`、`File::create`、`write_all`。唯一的檔案操作是第 329 行的 `create_dir_all`，建立 CDM 的儲存資料夾 | PASS |
| 3 (3) 音訊不經過本程序 | `mfplay.rs` 沒有 `cpal`。音訊段交給 Media Engine 的來源。工作階段只用 `MF_MEDIAKEYSESSION_TYPE_TEMPORARY`（第 309、577 行）。輸出保護用 `MF_MEDIA_ENGINE_OPM_HWND`（第 626 行），沒有指定 HDCP 等級 | PASS |
| 4. Linux 的單元測試 | 引用 `.merge-PR-448.log`：`platform::windows::mfdash::tests` 11 個與 `commands::mfprobe::tests::args` 都是 ok | PASS |
| Linux 上的指令 | `mfprobe 20`：印「此平台不支援」，結束碼 1。`mfprobe 5`：印 `Error: usage: omniplay mfprobe [secs >= 11] [--sl 2000\|3000]`，結束碼 1。`--help` 有 `mfprobe [secs] [--sl 2000\|3000]` | PASS |
| REQ-XPL-031 的 winni 實測 | 未驗證。lead 安排 | — |
