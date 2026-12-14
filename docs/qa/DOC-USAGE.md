# qa 報告：DOC-USAGE

- **Issue／PR：** issue #46，PR #47（合併 commit `9a97c30`）
- **內容：** `docs/usage.md`，只有文件
- **日期：** 2026-12-14
- **執行環境：** 主 tree。只執行 `nfview help` 與 `nfplay`（不加指令），不開視窗、不連網。
- **結論：** PASS（驗收條件 1～5 全部通過）。

## 結果

| 條件 | 結果 | 證據 |
|---|---|---|
| 1 指令與參數 | PASS | 文件 1.5 節的區塊和 `./target/release/nfview help` 的 12 行輸出逐字相同。`nfplay` 的用法行和不加指令時的輸出逐字相同。`catalog` 的用法字串在 `src/bin/nfview/commands/catalog.rs` 找得到。`browse` 的 `--cache-dir`、`--fake-delay-ms`、`--fake-fail` 和 op 清單，和 `commands/browse.rs` 的 `USAGE` 相同 |
| 2 快捷鍵表 | PASS | 6.1 節第 1 張表和 `docs/requirements/player.md` REQ-PLAY-070 的表逐列相同（9 列） |
| 3 錯誤訊息 | PASS | 見下方。文件的 98 個 code span 中，含空格或中文的都用 `rg -F` 查 `src`。查不到的 9 個是指令範例（例如 `cargo build --release`、`kill -9`），不是程式字串。另 1 個 `。這時執行` 是雙反引號 span 的解析誤判。程式碼區塊中的訊息另外逐則查過 |
| 4 sttc lint | PASS | `0 finding(s)` |
| 5 機密與商標 | PASS | `NetflixId=`、`SecureNetflixId=`、`nfvdid=` 0 筆。只有 cookie 名稱與存放位置。圖片語法、`.png`、`.svg` 0 筆 |

## 條件 3：訊息與來源檔

| 文件中的字串 | 來源檔 |
|---|---|
| `同時播放的名額已滿（E123）…等 2 分鐘後再重新播放。` | `src/netflix.rs` |
| `網路中斷，按播放鍵重試` | `src/ui.rs` |
| `NetflixId:`、`SecureNetflixId:`、`nfvdid (optional, Enter to skip):` | `src/netflix.rs` |
| `OK: cookies accepted by netflix.com` | `src/netflix.rs` |
| `NetflixId and SecureNetflixId are required` | `src/netflix.rs` |
| `usage: nfview play <id\|url>` | `src/bin/nfview/commands/play.rs` |
| ``(run `nfplay login`)`` | `src/catalog.rs`、`src/msl.rs` |
| `無法播放：`、`載入失敗：`、`準備播放…` | `src/browse.rs` |
| 7.2～7.4 節表格中的訊息 | 用 code span 檢查，都找得到 |

## 其他抽查

- 結束碼 130（Ctrl-C 與 SIGTERM）：`src/bin/nfview/commands/play.rs` 第 12、25 行。
- 字幕預設 `zh-Hant`：`commands/play.rs`、`src/netflix.rs`。`--sub-lang` 只在 `commands/test_play.rs`。
- 9 節的環境變數 `NFVIEW_NO_AUDIO`、`NFVIEW_INJECT_DECODE_ERR` 在 `src` 找得到。

## 指令

```
./target/release/nfview help
./target/release/nfplay          # 結束碼 1，印出用法
rg -o '`[^`]+`' docs/usage.md | sort -u     # 98 個 span，逐一 rg -F 查 src
node ~/.claude/skills/sttc/scripts/sttc_lint.mjs docs/usage.md   # 0 finding(s)
```

## v0.3.0-rc.1 重測

- **版本：** v0.3.0-rc.1（`fff5da5`）
- **檢查對象：** tag `v0.3.0-rc.1` 的檔案（`git show v0.3.0-rc.1:<檔案>`）。rc 執行檔在 `/home/foxdie/.local/opt/nfplay/v0.3.0-rc.1/`
- **日期：** 2026-12-14 23:50
- **結論：** PASS（條件 4）。tag 的 `docs/usage.md` 和 main 相同，條件 1～3、5 沿用 main 的結果。

| 項目 | 結果 | 證據 |
|---|---|---|
| 4 sttc lint | PASS | tag 的 `docs/usage.md`：`0 finding(s)` |
| 與 main 比較 | 相同 | `git diff v0.3.0-rc.1 main -- docs/usage.md` 沒有差異 |
| 錯誤訊息與 rc 相同 | PASS | rc 實測的訊息在文件中：`Error: 無法建立播放連線。請檢查網路後重新播放。`（bt）、E123 的訊息（DEF-E123-MSG） |

原始資料：`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/docchk/`（本機，沒有 commit）。腳本是上一層的 `docchk.sh`。
