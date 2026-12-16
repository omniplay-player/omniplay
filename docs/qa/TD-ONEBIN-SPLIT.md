# qa 報告：TD-ONEBIN-SPLIT

- **Issue／PR：** issue #128，PR #129（合併 commit `6069e00`）
- **版本：** main `370b2f7`（含 `6069e00`）。執行檔是主 tree 的 `target/release/nfview` 與 `nfpoc`（01:20:31 build），複製一份後測。對照是 v0.3.0-rc.1 的 `nfplay`（`/home/foxdie/.local/opt/nfplay/v0.3.0-rc.1/`）。不是 rc（v0.4.0）。
- **日期：** 2026-12-15 01:21～01:55
- **執行環境：** 只用公開測試內容，不連 Netflix。regress 經 `tools/lowload.sh --max 4`。
- **結論：** PASS（驗收條件 1～5）。

## 結果

| 條件 | 結果 | 證據 |
|---|---|---|
| 1 `src/bin/nfplay.rs` | PASS | 不存在 |
| 1 `nfpoc` 不帶參數 | PASS | 結束碼 1：`usage: nfpoc test-license \| test-decrypt <file> \| probe <title-id\|watch-url> \| bench [cdm\|ffmpeg\|ffmpeg1] [frames]`。含 `login` 或 `play` 的行 0 |
| 2 mpv 的連結 | PASS | `rg -n 'link\(name = "mpv"\)' src`：0 筆 |
| 2 `ldd` | PASS | 含 mpv 的行：`nfview` 0，`nfpoc` 0。對照的 v0.3.0 `nfplay` 是 1 |
| 3 `nfplay login` | PASS | `rg -n 'nfplay login' src docs/usage.md`：0 筆 |
| 4 regress | PASS | `--base <v0.3.0-rc.1 的結果>`：`summary pass=16 diff=0`，結束碼 0。`load_max=3.88 lowload=1` |
| 5 `test-license` | PASS | `nfplay` 與 `nfpoc` 相同：`challenge: 1714 bytes`、`license: 1228 bytes`，5 個 key 都是 `status usable`，結束碼 0 |
| 5 `test-decrypt` | PASS | 公開測試檔 `v-0576p-1400k-libx264.mp4`（10846746 bytes）：2 個執行檔都是 `ok 1300 fail 0`，結束碼 0 |
| 5 `probe`、`test-decrypt` 不帶參數 | PASS | 都印用法，結束碼 1，沒有 panic |

- 條件 4 的 `cargo test` 與 clippy 依 platform 的結果（lib 273 passed，clippy exit 0）。
- `test-decrypt` 只印成功與失敗的樣本數。測試檔從公開的測試內容網址下載，放在 scratchpad。
- `probe` 與 `bench` 要用 Netflix，沒有執行。

## 原始資料

`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/onebin/` 與 `/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/onebin.log`（本機，沒有 commit）。腳本是 `/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/onebin.sh`。

## v0.4.0-rc.1 重測

- **版本：** v0.4.0-rc.1（`526e24b`）
- **執行檔：** `~/.local/bin/omniplay-rc`（`/home/foxdie/.local/opt/omniplay/v0.4.0-rc.1/omniplay`，sha256 開頭 `7948add908d8798e`）
- **判定：** PASS（不用帳號的範圍）
- **日期：** 2026-12-17 00:34～00:36
- **執行環境：** 原始碼的檢查用 `git grep 526e24b`。`ldd` 看 rc 的執行檔。load 32.89。

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| 1 `src/bin/nfplay.rs` | PASS | `526e24b` 沒有這個檔 |
| 2 mpv 的連結 | PASS | `git grep -n 'link(name = "mpv")' 526e24b -- src`：0 筆 |
| 2 `ldd` | PASS | rc 的 `omniplay` 含 mpv 的行：0 |
| 3 `nfplay login` | PASS | `git grep -n 'nfplay login' 526e24b -- src docs/usage.md`：1 筆，在 `docs/usage.md` 第 46 行。這行是 TD-ONEBIN-TOOLS 加的相容外殼說明（`nfplay login` 改執行 `omniplay login netflix`），不是登入的用法。`src` 是 0 筆 |
| 4 regress | PASS | qa-2 的 rc regress：`summary pass=16 diff=0`，`load_max=35.45 lowload=1`（`--max 99 --hold 1`，`--base` 是 platform 的 m187 結果） |
| 4 `cargo test`、clippy | PASS | rc 的 `cargo test --release --locked`（platform，`docs/releases/v0.4.0-rc.1.log`，`526e24b`）：lib 587 passed，0 failed，4 ignored。omniplay bin 19 passed。rc 沒有跑 clippy，clippy 以合併時 platform 的結果為準 |

### 沒有重測的項目

- 條件 1 的 `nfpoc` 不帶參數、條件 5 的 `test-license`、`test-decrypt`、`probe`：`nfpoc` 是開發用的執行檔，release 不安裝（REQ-CLI-013）。rc 的安裝目錄沒有 `nfpoc`。qa-2 不 build，所以沒有執行。
- `probe` 與 `bench` 要用 Netflix，main 驗收時也沒有執行。

- 記錄：`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/1a420cf8-135d-4922-a2ee-592406c46d2f/scratchpad/A/cli.log`。
