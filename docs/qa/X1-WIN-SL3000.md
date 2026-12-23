# qa 報告：X1-WIN-SL3000

- **Issue：** #461（PR #464）
- **合併 commit：** `5e55f760`（0.10.0）。測試報告 `docs/test-reports/X1-WIN-SL3000.md`（`0549f868`）。
- **版本：** v0.10.0-rc.1（`0549f868`）
- **執行檔（Linux）：** `~/.local/bin/omniplay-rc`（32514192 bytes，sha256 開頭 `196fb05448e000a6`，`--version` 印 `omniplay 0.1.0 (0549f868)`）
- **日期：** 2026-12-23
- **方式：** lead 在 #461 的指示。Linux 端確認 build、test 照常通過，文件已合併。Windows 端的 SL3000（`--no-audio`）實機結果引用 win-lead 在 #461 的紀錄與 `docs/platforms/windows/sl3000.md`。qa 沒有操作 home。
- **判定：** PASS。

## Linux 端

| 條件 | log 或步驟 | 結果 |
|---|---|---|
| rc.1 的 build、test | `docs/releases/v0.10.0-rc.1.log`：`1104 passed; 0 failed; 4 ignored`，另一組 `29 passed`。`FAILED`、`panicked` 都是 0 行 | PASS |
| 新選項的測試 | 同一份 log：`commands::mfprobe::tests::args ... ok` | PASS |
| Windows 建置 | main `0549f868` 的 Actions run 51220841043：`linux` 與 `windows` 都是 success | PASS |
| 改動只在 Windows 建置 | `git diff b2af9aa0 0549f868 -- src`：只有 `src/bin/omniplay/commands/mfprobe.rs` 與 `src/platform/windows/mfplay.rs` | PASS |
| Linux 的 `mfprobe` | `omniplay-rc mfprobe` 印「此平台不支援」。改動前的版本沒有比對 | 參考 |
| 文件已合併 | `0549f868` 有 `docs/platforms/windows/sl3000.md`（新增）與 `docs/platforms/windows/t2-mfprobe.md` | PASS |

## Windows 端（home，引用）

- **電腦：** home，Windows 11 Pro 22621.4387，RTX 3060 Ti，驅動 32.0.16.1088。
- **執行者：** swe-300 在 home 的 worktree build，win-lead 審查。紀錄是 `sl3000.md` 第 3 節。
- **內容：** Tears of Steel（PlayReady 測試伺服器），影像與聲音用同 1 把金鑰。只連 `test.playready.microsoft.com`，沒有用服務的帳號與租約。

| 實驗 | 參數 | license 的 `sl` | 結果 | 結束碼 |
|---|---|---|---|---|
| 基準 3000 | `30 --sl 3000` | 3000 | `license ok level=SL3000`，之後 `engine error 4 code=0x8004B821` | 1 |
| 基準 2000 | `30 --sl 2000` | 2000 | `license ok level=SL2000`，`size=1927x860` | 0 |
| E1 | `30 --sl 3000 --no-audio` | 3000 | `license ok level=SL3000`，`size=1927x860` | 0 |
| E2 | `30 --sl 3000 --license-sl 2000` | 2000 | `license ok level=SL3000`，`size=1927x860` | 0 |

- E1 的 log 有 `audio off`、`playing`、`size=1927x860`、`30 s done`。`challenge` 與 `license` 行只有長度。
- `0x8004B821` 是 `MSPR_E_CERTIFICATE_SECURITY_LEVEL_TOO_LOW`。
- win-lead 決定採 D：SL3000 只用 `--no-audio` 驗證影像，紀錄寫「只有影像」。影音一起的驗證照舊用 `--sl 2000`。A（影像與聲音分開金鑰）留給 X1-windows-play。lead 同意。

## 限制

- E1 的「可播放」依據是 log 的 `playing`、`size=` 與結束碼。沒有人看畫面、聽聲音（`sl3000.md` 第 3 節）。
- 「聲音在軟體路徑（SL2000）解密」是推論，沒有直接觀察。
- 不帶參數的 `mfprobe`（先試 SL3000、有聲音）在 home 仍以 `0x8004B821` 結束。本任務不改這個行為。
- E2 的 log 印 `license ok level=SL3000`，但 license 的 `sl` 是 2000。`level=` 是 key system 的等級。
- review 的 2 則註記不擋合併：
  - `t2-mfprobe.md` 第 5 節的成功範例和 home 的預設執行不符。
  - `sl3000.md` 第 4 節沒有記 win-lead 的決定。
