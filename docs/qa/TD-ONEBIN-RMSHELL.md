# qa 報告：TD-ONEBIN-RMSHELL

- **Issue／PR：** issue #282，PR #283（合併 commit `b574830`）
- **版本：** 主 tree 的 `tools/release.py`、`tools/test_release.py`、`docs/usage.md`。這 3 個檔和 `b574830` 相同（`git diff --stat b574830 HEAD` 沒有輸出）。
- **日期：** 2026-12-17 05:00～05:05
- **判定：** PASS

## 測試條件

- 只用暫時目錄。`OMNIPLAY_RELEASE_ROOT` 指到 qa scratchpad 下的新目錄，bin 目錄是 `<root>/bin`。
- 4 個外殼從實際的 `~/.local/bin` 複製（只讀）。測試前後比較實際 4 個檔的 sha256。
- 用 `import release` 呼叫 `install()` 與 `link()`。沒有執行 `release.py` 的 cut、rc、promote，沒有 push 或打 tag。
- 腳本：qa scratchpad 的 `rmshell/sim.py`（本機，沒有 commit）。

## 結果

| 驗收 | 情況 | 結果 | 判定 |
|---|---|---|---|
| 1 | 4 個 0.4.0 外殼、`omniplay` 與 `omniplay-rc` 指向 0.4.0、自己的檔案 `mine`。安裝 `v0.5.0-rc.1` 後 `link(dest, "-rc")` | 印 `removed old shells: nfview nfview-rc nfplay nfplay-rc`。剩 `mine`、`omniplay`（仍指向 0.4.0）、`omniplay-rc`（指向 `v0.5.0-rc.1`） | PASS |
| 1 | 接著安裝 `v0.5.0` 後 `link(dest, "")` | 回傳 `['omniplay']`，`omniplay` 指向 `v0.5.0`。0.4.0 的安裝目錄與 `mine` 保留 | PASS |
| 2 | `nfview` 換成自己寫的 script，`nfplay-rc` 換成指向 `/usr/bin/true` 的連結 | 這 2 個各印 1 行 `WARN … is not a compatibility shell of release.py; kept`，沒有刪除。其他 2 個外殼刪除（`removed old shells: nfview-rc nfplay`）。promote 時再印同樣 2 行警告 | PASS |
| 3 | `python3 -I -B tools/test_release.py` | `Ran 11 tests`，`OK` | PASS |
| 4 | `rg -n 'nfplay\|nfview' docs/usage.md` | 5 行（第 53、57、58、59、71 行），都是舊資料目錄與快取目錄的說明 | PASS |
| 5 | `cargo test` | 以 platform 的結果為準：lib 720 passed，`omniplay` 執行檔 23 passed（`docs/test-reports/TD-ONEBIN-RMSHELL.md`）。這次合併沒有改 `src` | PASS |

- 2 種情況結束後，實際 `~/.local/bin` 的 4 個外殼 sha256 都和測試前相同（`real ~/.local/bin shells unchanged: True`）。

## 注意事項

- 下次 `release.py rc 0.5.0` 會刪除實際 `~/.local/bin` 的 4 個外殼。現在 4 個都還在（`nfplay`、`nfplay-rc`、`nfview`、`nfview-rc`）。
- `docs/usage.md` 第 53 行寫舊版的目錄名稱，不是指令名稱。

## 沒有驗證的項目

- 實際執行 `release.py rc` 與 `promote`：要等 0.5.0 切線。
- `NFVIEW_*` 環境變數名稱：`docs/usage.md` 沒有出現，程式沒有改（lead 決定第 3 點）。

## v0.5.0-rc.1 確認

- **版本：** v0.5.0-rc.1（`0121c5a4`）
- **執行檔：** `~/.local/bin/omniplay-rc` → `~/.local/opt/omniplay/v0.5.0-rc.1/omniplay`（sha256 開頭 `af6eb69ae0a11b30`）
- **判定：** PASS
- **日期：** 2026-12-17 23:36

| 項目 | 判定 | 證據 |
|---|---|---|
| `~/.local/bin` 沒有相容外殼 | PASS | `ls ~/.local/bin \| rg -c 'nfplay\|nfview'`：0。`omniplay` 開頭的只有 `omniplay`、`omniplay-dev`、`omniplay-rc` |
| `omniplay-rc` 指向 rc | PASS | `readlink`：`~/.local/opt/omniplay/v0.5.0-rc.1/omniplay`。安裝目錄只有 `omniplay` 1 個檔 |

## v0.5.0-rc.2

- **版本：** v0.5.0-rc.2（`a5726faa`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `06c2093d36dfa860`）
- **判定：** 引用 v0.5.0-rc.1 的結果（上一節）。
- **日期：** 2026-12-18
- **理由：** rc.1 到 rc.2 只多 1 個 commit `a5726faa`（DEF-NAVBAR-HIGHLIGHT）。它只改 `src/browse.rs`（1 行）與 `src/browse_home.rs`（詳細頁的導覽列反白）。本任務的驗收不含導覽列反白，所以沒有重跑。
- **rc.2 的 `cargo test`：** `docs/releases/v0.5.0-rc.2.log`，lib `812 passed; 0 failed; 4 ignored`，`omniplay` 執行檔 24 passed。

## v0.5.0-rc.3

- **版本：** v0.5.0-rc.3（`d5867fa3`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `d65df4a29211b955`）
- **判定：** 引用上一節 v0.5.0-rc.2 的結果。
- **日期：** 2026-12-18
- **理由：** rc.2 到 rc.3 只多 1 個 commit `d5867fa3`（DEF-BACK-SHRINK）。它只改 `src/ui.rs`（視窗最大化時不拖動）與 `docs/usage.md`（1 行）。照 `handoff/RC-v0.5.0-pm.md` 第 12 節，沒有重跑。
- **rc.3 的 `cargo test`：** `docs/releases/v0.5.0-rc.3.log`，lib `813 passed; 0 failed; 4 ignored`，`omniplay` 執行檔 24 passed。
