# qa 報告：X1-windows-build

- **Issue：** #443（PR #445）
- **合併 commit：** `88dd1e60`（0.8.0）
- **執行檔：** main `53397454` 用 `git archive` 取出後 build，31974048 bytes。platform 的執行檔是 31974032 bytes。差 16 bytes 的原因：取出的原始碼沒有 `.git`，`--version` 印 `omniplay 0.1.0 (unknown)`。`53397454` 包含本任務。
- **日期：** 2026-12-22
- **方式：** REQ-XPL-030 (1)、(2)、(3)、(6) 與 issue 的驗收 4。Linux 上執行與讀原始碼。(4)、(5) 在 winni 執行，由 lead 安排。
- **執行環境：** 每次用新的暫時 `HOME` 與 4 個 `XDG_*`。開視窗的指令加主 tree 的 `tools/headless.sh`。設 `OMNIPLAY_NO_AUDIO=1`。只用公開測試內容，沒有送服務的請求。

## 結果：PASS（Linux 上能驗證的範圍）

| 條件 | log 或步驟 | 結果 |
|---|---|---|
| (1) Windows 建置 | PR #445 的 `windows` check pass（1m37s）。main `53397454` 的 Actions run 51047148593：`windows` success。下載 artifact `omniplay-windows`：`omniplay.exe` 23575552 bytes，`file` 判定是 `PE32+ executable for MS Windows 6.00 (console), x86-64` | PASS |
| (2) Linux 的 build、test、clippy | 引用 `docs/test-reports/.merge-PR-445.log`：`1058 passed; 0 failed; 4 ignored`，另一組 `26 passed`。`FAILED` 與 `panicked` 都是 0 行。前次是 1043＋24 | PASS |
| (3) `test-play 20` 和修改前相同 | 見下表。修改前用 v0.7.0-rc.1（`db917099`）的執行檔。2 個執行檔的結束碼都是 0，`panic` 0 行 | PASS |
| (6) Windows 的建置沒有 `libc::`、`std::os::unix`、`XDG_` | 見下方「原始碼檢查」 | PASS |
| 驗收 4：Windows 的資料夾 | 引用 `.merge-PR-445.log`：`platform::windows::tests` 9 個與 `platform::xdg::tests` 3 個都是 ok。其中有 `dirs_appdata_localappdata`、`dirs_state_paths_under_appdata`、`dirs_profile_fallback` | PASS |
| (4) winni 執行 `--version` | 未驗證。lead 安排在 winni 執行 | — |
| (5) winni 的設定檔位置 | 未驗證。lead 安排在 winni 執行 | — |

`test-play 20`（Sintel）：

| 項目 | 本版 `53397454` | 修改前 `db917099` |
|---|---|---|
| 影片 | `[video] path=cdm scheme=cenc segment=1 1920x818` | 相同 |
| 第 1 格 | `t=0.781` | `t=0.753` |
| 畫格 | `frames: shown=481 dropped=0 (0.00%) span=20.51s avg_fps=23.40` | 相同 |
| 同步 | `n=457 mean=-0.7ms p95\|err\|=1.3ms max\|err\|=10.5ms` | `n=457 mean=-0.9ms p95\|err\|=2.0ms max\|err\|=10.8ms` |
| license | `license end (no-auth proxy: no release request)` | 相同 |

## 原始碼檢查（`53397454`）

- `libc::` 的呼叫在 9 個檔。每處都在 `#[cfg(unix)]` 之下：
  - `bench.rs`（`getrusage`）、`disney_auth.rs`（`termios`）、`subs_render.rs`（`mmap`）。
  - `catalog_cache.rs`（`localtime_r`）、`browse.rs` 第 5557 行（`kill`）、`youtube_bg.rs`（`kill`）。
  - `platform/mod.rs` 的 `exit_now`（`_exit`）。
- `std::os::unix` 有 10 處。3 處的前一行是 `#[cfg(unix)]`（`migrate.rs` 第 101 行、`youtube_bg.rs` 第 16 行、`fsperm.rs` 第 9 行）。其他 7 處在測試模組內，不進 Windows 的執行檔。
- `XDG_` 只在 `platform/xdg.rs` 與 `poster.rs` 第 962 行。`platform/mod.rs` 用 `#[cfg(unix)] pub mod xdg;` 載入 xdg。`poster.rs` 的那個函式在 `#[cfg(unix)]` 之下。
- `omniplay.exe` 的字串：沒有 `XDG_CONFIG_HOME`，有 `APPDATA`。

## 其他

- 觀察，不在本任務的驗收：`omniplay.exe` 的字串中有 Linux 的 CDM 路徑 `/opt/google/chrome/WidevineCdm/…/libwidevinecdm.so`，也有錯誤注入的訊息文字 `DecryptAndDecodeFrame (injected)`。這些是常數字串。本報告沒有確認 `cdm/shim.cpp` 是否連結進 Windows 版。[推論] 這不違反 REQ-XPL-030，因為 Windows 版不載入 CDM。

## v0.8.0-rc.1 確認

- **版本：** v0.8.0-rc.1（`9c0ecc6a`）
- **判定：** PASS。(4) 在 winni，(5) 在 home，結果見下方「Windows 實機」
- **日期：** 2026-12-22 21:25
- **方式：** `handoff/RC-v0.8.0-pm.md` 第 3 節。

| 條件 | 結果 |
|---|---|
| (1) Windows 建置 | main `9c0ecc6a` 的 Actions run 51066909603（`push`）：`linux` 與 `windows` 都是 success。artifact `omniplay-windows` 的 `omniplay.exe` 23554048 bytes，sha256 開頭 `32664fc2496d5639`，`file` 判定是 `PE32+ executable for MS Windows 6.00 (console), x86-64`。檔內的版本字串是 `omniplay 0.1.0 (9c0ecc6a)` |
| (2) Linux 的 build、test | 引用 `docs/releases/v0.8.0-rc.1.md`：build／test PASS，合計 1118 passed |
| Linux 的 rc 執行檔 | `~/.local/bin/omniplay-rc --version` 印 `omniplay 0.1.0 (9c0ecc6a)` |
| (6) 與驗收 4 | Windows 的程式碼（`src/platform/windows`、`windows.rs`）在 `53397454` 和 `9c0ecc6a` 之間沒有差別。引用上方的結果 |
| (4) winni 執行 `--version` | PASS，見下方 |
| (5) 設定檔位置 | PASS（home），見下方 |

### Windows 實機（lead 執行，qa 引用 issue #443 的 lead 留言）

- **執行檔：** v0.8.0-rc.1 的 `omniplay.exe`，Actions run 51066909603 的 artifact，sha256 開頭 `32664fc2`。和上表 (1) 的檔案相同。
- **電腦：**
  - (4)：winni（2026-12-22，第 1 部分）。
  - (5) 與 M1：home。Windows 11 Pro 組建 22621，RTX 3060 Ti（2026-12-23，第 2 部分）。在使用者桌面的工作階段執行。
  - lead 決定 149：(5) 在 home 做，winni 的 (5) 不另外補做。

| 條件 | lead 的紀錄 | 結果 |
|---|---|---|
| (4) `--version` | winni 經 ssh 執行：`omniplay 0.1.0 (9c0ecc6a)`，exit 0。home 也是相同輸出，exit 0 | PASS |
| (5) 設定檔位置 | 見下方 | PASS（home） |

(5) 的經過（home，`browse --fake tests\fixtures\browse`）：

- 第 1 次啟動：設定檔選單是 not chosen，`%APPDATA%\omniplay` 還不存在。
- 按 `Enter` 選 #1：log 有 `remembered in services.json`。檔案是 `%APPDATA%\omniplay\fake\services.json`，51 bytes。
- 關閉後重開：log 有 `remembered #1` 與 `#1 in use`，直接進首頁。`services.json` 還在，51 bytes。
- `%LOCALAPPDATA%\omniplay` 底下只有 `fake`。2 個資料夾都沒有 `.config` 與 `.local`。
- winni 的第 1 部分到設定檔選單為止：
  - state dir 是 `%APPDATA%\omniplay/fake`。
  - cdm 與 cache 在 `%LOCALAPPDATA%\omniplay/fake`。
  - 這部分和 home 的結果一致。

其他（不在本任務的驗收）：

- M1（home）：
  - `Enter` 開詳細頁：`page=details open`，焦點在「接續播放」。
  - `Esc`：`page=home back`。
  - 播放：印 1 行 `error: 此平台沒有 Widevine CDM 的播放路徑，不能播放這個內容（REQ-XPL-030）`，exit 1。REQ-XPL-030 規定 Windows 版遇到要 CDM 的內容時，印 1 行錯誤後結束。lead 判定符合規定。錯誤改在畫面上顯示屬於介面改善，由 pm 另外登錄。
- mfprobe T2（home，各 30 秒）：
  - `--sl 2000`：`license ok level=SL2000`，exit 0。
  - `--sl 3000`：`license ok level=SL3000` 之後是 `engine error 4 code=0x8004B821`，exit 1。
  - winni 與 home 的結果相同。這項錯誤在 X1-windows-play 處理。
- qa 沒有直接操作 winni 與 home。以上是 lead 的紀錄。
