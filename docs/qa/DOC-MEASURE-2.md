# qa 報告：DOC-MEASURE-2

- **Issue／PR：** issue #77，PR #78（合併 commit `e84f11c`）

## v0.3.0-rc.1 重測

- **版本：** v0.3.0-rc.1（`fff5da5`）
- **檢查對象：** tag `v0.3.0-rc.1` 的檔案（`git show v0.3.0-rc.1:<檔案>`）。rc 執行檔在 `/home/foxdie/.local/opt/nfplay/v0.3.0-rc.1/`
- **日期：** 2026-12-14 23:50
- **結論：** PASS（條件 3、4）。條件 1、2 是內容項目，review 已 PASS。

| 項目 | 結果 | 證據 |
|---|---|---|
| 3 `REQ-PLAY-112` | PASS | tag 的 `tools/regress.sh`：`rg` 0 筆 |
| 3 shellcheck | PASS | tag 的 `tools/regress.sh` 沒有警告 |
| 4 sttc lint | PASS | tag 的 `docs/workflow/measure.md`：`0 finding(s)` |
| 決定 53 的負載規則 | PASS | rc 的判定量測都是 `--max 4`，`lowload=0` 的結果都重跑（tsl 第 2 次、sbgcpu 不透明度 60） |

原始資料：`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/docchk/`（本機，沒有 commit）。腳本是上一層的 `docchk.sh`。
