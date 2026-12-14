# qa 報告：TD-RENAME-CLI

- **Issue／PR：** issue #123，PR #124（合併 commit `8159581`）
- **版本：** main `0bd0b86`（含 `8159581`）。執行檔是主 tree 的 `target/release/nfview`（23:03:19 build），複製一份後測。不是 rc（v0.4.0）。
- **日期：** 2026-12-14 23:17～23:18
- **執行環境：** 主 tree 的 `tools/headless.sh`，聲音送 `nfnull`。不連 Netflix。`login` 用空的暫存目錄當 `HOME` 與 `XDG_CONFIG_HOME`，每個欄位都只按 Enter。
- **結論：** PASS（驗收條件 1～4）。條件 5 依 platform 的結果。

## 結果

| 條件 | 結果 | 證據 |
|---|---|---|
| 1 `nfview login` | PASS | 結束碼 2。stderr 1 行：`usage: nfview login <service>; services: netflix` |
| 1 `nfview login abc` | PASS | 結束碼 2。stderr 2 行：`unknown service: abc` 與同一行 usage |
| 1 `nfview login netflix`，欄位都按 Enter | PASS | 結束碼 1：`Error: NetflixId and SecureNetflixId are required`。暫存目錄內 0 個檔案。使用者設定目錄的 `stat -c '%Y %s'` 前後相同（不讀內容） |
| 2 `nfview --help` | PASS | 2 段：不帶指令、`browse`、`login`、`play`，以及「開發用」的 9 個指令 |
| 2 `nfview --fake <fixture>` | PASS | 結束碼 0，`page=home ready ms=506`（< 5 s） |
| 2 `nfview browse --fake <fixture>` | PASS | 結束碼 0，`page=home ready ms=505` |
| 3 `nfview play https://example.com/x` | PASS | 結束碼 2，stderr 1 行：`無法播放：不認得的網址或 id：https://example.com/x。…` |
| 3 `nfview play abc` | PASS | 結束碼 2，stderr 1 行 |
| 4 環境變數新舊名稱 | PASS | 見下表 |

條件 4 用 REQ-PLAY-056 的方法（`tools/perf/sub_bg_measure.py`）。`test-play` 播 Sintel，在 11 s 的字幕截 2 張圖：開字幕 1 張，關字幕 1 張當底圖。

| 設定 | 預期 | 結果 |
|---|---|---|
| 都沒設 | 沒有底框 | `diff=+0.00` |
| 只設 `OMNIPLAY_SUB_BG_OPACITY=60` | 60% | `ratio=0.4008 err=+0.16` |
| 只設 `NFVIEW_SUB_BG_OPACITY=60` | 60% | `ratio=0.4008 err=+0.16` |
| 新名稱 0，舊名稱 60 | 用新名稱（沒有底框） | `diff=+0.00` |
| 新名稱 60，舊名稱 0 | 用新名稱（60%） | `ratio=0.4008 err=+0.16` |
| 新名稱是空字串，舊名稱 60 | 空字串算沒設，用舊名稱 | `ratio=0.4008 err=+0.16` |

- 另外 2 個新名稱：`OMNIPLAY_SUB_LANG=en` 的 `play --fake` 印 `subtitles=en via=default`。`OMNIPLAY_NO_AUDIO=1` 的 `test-play` 印 `clock: monotonic`。
- 每次執行都 rc=0，沒有 panic，沒有 core dump。

## 條件 5（依 platform）

- `cargo test`：lib 270 passed（合併前 265），nfview bin 4 passed，0 failed。
- `tools/regress.sh --base <v0.3.0-rc.1 的結果>`：`summary pass=16 diff=0`，`lowload=1`。
- `cargo clippy --all-targets -- -D warnings`：exit 0。
- 來源：`docs/test-reports/TD-RENAME-CLI.md`。

## 沒有測的項目

- `nfview` 不帶參數也不帶 `--fake`：會用真實帳號開選片畫面，要租約。條件 2 寫明用 `--fake` 的 fixture。

## 原始資料

`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/rcli/`（本機，沒有 commit）。腳本是上一層的 `rcli.sh`。
