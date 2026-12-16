# 測試報告：DEF-POSTER-CACHE-PATH

- **Issue／PR：** issue #242，PR #243（head `66eada4`）
- **Review：** PASS（issue #242 lead 留言）
- **合併 commit：** `3771d4b`（`tools/issue.py merge 243`）
- **版號線：** v0.4.0
- **日期：** 2026-12-16

## 改動檔案（PR）

- `src/poster.rs`（+20 −5）：海報快取改到 `$XDG_CACHE_HOME/omniplay/posters/`。沒有設定 `XDG_CACHE_HOME` 時用 `~/.cache/omniplay/posters/`。舊的 `nfview/posters/` 不搬、不讀、不刪（lead 決定 99）。
- `docs/usage.md`（+2 −2）：路徑說明。

## 檢查程序

1. 合併前確認 PR head 是 `66eada4`。
2. 合併經 `tools/lowload.sh --max 99 --hold 1` 取得 `nfperf.lock` 後執行（等待 1 s），再執行 `tools/issue.py merge 243`。
3. base 是 DEF-BRW-HWHEEL 合併後的 `omniplay`（`ea4afa2`）。新版是 platform-merge 的 `omniplay`（`72abf78`，和 `3771d4b` 只差 `docs`、`tasks`、`handoff`）。
4. 開視窗的指令加主 tree 的 `tools/headless.sh`。每次用新的暫時 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`，設定 `OMNIPLAY_NO_AUDIO=1`。`XDG_CACHE_HOME` 分成有設定（暫時目錄）與沒有設定 2 種。只用 `--fake` 與公開測試內容，沒有送 Netflix 或 Disney+ 的請求。
5. 執行前記下時間，執行後用 `fd -uu -t f --newer <時間>` 列出新檔。Mesa、RADV 的著色器快取與 PulseAudio 的檔案不列入。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 583 passed，4 ignored，0 failed（合併前 582）。`omniplay` 執行檔 19 passed（和合併前相同） |
| 驗收 1 | 同上 | `poster::tests::cache_dir_paths` ok |
| clippy | `cargo clippy --release --locked --all-targets -- -D warnings`（platform-merge） | exit 0 |
| docs | `sttc_lint docs/usage.md` | 0 筆 |
| 合併與 push | `tools/issue.py merge 243` | `MERGED PR #243 (DEF-POSTER-CACHE-PATH) as 3771d4b; pushed main` |
| 驗收 2，base，有 `XDG_CACHE_HOME` | `browse --fake`，選片播放、Esc | exit 0。log `poster cache <暫時目錄>/xcache/nfview/posters`。新檔：`nfview/posters/` 47 個 |
| 驗收 2，新版，有 `XDG_CACHE_HOME` | 同上 | exit 0。log `poster cache <暫時目錄>/xcache/omniplay/posters`。新檔：`omniplay/posters/` 47 個，`nfview/` 0 個 |
| 驗收 2，新版，沒有 `XDG_CACHE_HOME` | 同上 | exit 0。log `poster cache <暫時 HOME>/.cache/omniplay/posters`。新檔：`.cache/omniplay/posters/` 47 個，`nfview/` 0 個 |
| 其他新檔 | 同上（3 次） | 只有 `omniplay/catalog/<服務>/<雜湊>/`（各 1 個）與 `.local/share/omniplay/cdm`（1 個） |
| 播放不變 | base 與新版（有 `XDG_CACHE_HOME`） | `license released` 都是 1 次。去掉時間欄位與海報目錄名稱後 0 行差異 |
| regress | `tools/regress.sh --base <DEF-BRW-HWHEEL 的結果>` | `summary pass=16 diff=0`，exit 0 |

- `load_max` 是 19.66（合併）與 13.49（regress），本機有不屬於本專案的負載。結果都通過門檻，依決定 79 採用。

## 沒有驗證的項目

- 使用者真實的 `~/.cache/nfview/posters/` 有舊檔時的行為：這裡只用暫時目錄，沒有讀使用者的快取。新版不讀舊目錄，第 1 次啟動會重新下載海報。

## 交給 qa

- 照 issue #242 的驗收條件。
- 啟動後 log 的 `[browse] poster cache` 應是 `~/.cache/omniplay/posters`（或 `$XDG_CACHE_HOME/omniplay/posters`）。
