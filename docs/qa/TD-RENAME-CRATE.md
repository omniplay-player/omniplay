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
