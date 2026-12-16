# qa 報告：TD-RENAME-CRATE

- **Issue／PR：** issue #89，PR #90（合併 commit `d3a56df`）
- **版本：** main `ca81487`（含 `d3a56df`）。執行檔是主 tree 的 `target/release/nfview`（22:46:39 build，來源 `d3a56df`），複製一份後測。不是 rc（v0.4.0）。
- **日期：** 2026-12-14 22:53～23:11
- **執行環境：** 主 tree 的 `tools/headless.sh`，聲音送 `nfnull`。只用公開測試內容。2 次 `regress.sh` 都經 `tools/lowload.sh --max 4`，都是 `lowload=1`。
- **結論：** PASS（驗收條件 1、4、5）。條件 2、3 是原始碼項目，見 `docs/test-reports/TD-RENAME-CRATE.md`。

## 結果

| 條件 | 結果 | 證據 |
|---|---|---|
| 1 執行檔名稱不變 | PASS | `target/release/` 有 `nfview`、`nfplay`，沒有 `omniplay` |
| 4 回歸（改名前為基準） | PASS | 基準：v0.3.0-rc.1 的 nfview（改名前），load 2.76～3.58，`lowload=1`。比較：main 的 nfview，load 2.64～3.61，`lowload=1`。`summary pass=16 diff=0` |
| 5 沒有舊的 crate 名稱 | PASS | `rg -n 'nfplay::' src`：0 筆 |

比較那次的主要數值：`play.dropped_pct=0.00`、`play.p95_err_ms=0.9`、`play.nonmono=0`、`audio.diff_ms=+0.00`、`index.fragments=222`，3 個指令的結束碼都是 0。

- 2 次回歸執行時，同時有 RC-v0.3.0 租約的 Netflix 播放（b3a 22:57:41～22:59:52，b3b 23:04:59～23:05:33）。`lowload.sh` 只看系統負載，2 次的負載都低於 4。比較結果 16 項都 PASS。
- platform 那次的比較是 `lowload=0`。這次重跑後，2 次都是 `lowload=1`。

## 原始資料

`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/trc/`（本機，沒有 commit）。腳本是上一層的 `trc.sh`。

## v0.4.0-rc.1 重測

- **版本：** v0.4.0-rc.1（`526e24b`）
- **執行檔：** `~/.local/bin/omniplay-rc`（`/home/foxdie/.local/opt/omniplay/v0.4.0-rc.1/omniplay`，sha256 開頭 `7948add908d8798e`）
- **判定：** PASS（不用帳號的範圍）
- **日期：** 2026-12-17 00:34～00:36
- **執行環境：** 原始碼的檢查用 `git grep 526e24b`。執行檔只看安裝目錄，沒有執行播放。load 32.89。

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| 1 執行檔名稱 | PASS | 條件 1 的「名稱不變」在 TD-ONEBIN-TOOLS 改成 `omniplay`。rc 的安裝目錄只有 `omniplay`。`~/.local/bin` 的 rc 連結是 `omniplay-rc`，`nfview-rc`、`nfplay-rc` 是相容外殼（見 TD-ONEBIN-TOOLS 的 rc 一節） |
| 4 回歸 | PASS | qa-2 的 rc regress：`summary pass=16 diff=0`，`load_max=35.45 lowload=1`（`--max 99 --hold 1`，`--base` 是 platform 的 m187 結果） |
| 5 沒有舊的 crate 名稱 | PASS | `git grep -n 'nfplay::' 526e24b -- src`：0 筆 |

- 記錄：`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/1a420cf8-135d-4922-a2ee-592406c46d2f/scratchpad/A/cli.log`。
