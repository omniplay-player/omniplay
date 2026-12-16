# 測試報告：NF-LEASE-TRIAL

- **Issue／PR：** issue #214，PR #215（head `f45e5a1`）
- **Review：** 第 2 輪 PASS（issue #214 lead 留言）
- **合併 commit：** `c92d3c3`（`tools/issue.py merge 215 --force`）
- **核准：** lead 決定 92（`25d6dd8`）。`--force` 只豁免版本範圍，其他檢查照常。
- **日期：** 2026-12-16

## 改動檔案

`tools/nflease.py`、`tools/test_nflease.py`、`tools/patrol.py`、`tools/hooks/display_guard.py`、`tools/hooks/test_display_guard.py`。Netflix 第 2 路試用槽（REQ-MSV-031、032），規則見 PR #215 內文。開發工具，不影響出貨的程式。

## 檢查程序

1. 合併前確認 PR head 是 `f45e5a15dc8af61ea008608f4b5e4f9e361a0c14`。
2. 合併經 `tools/lowload.sh --max 99 --hold 1` 取得 `nfperf.lock` 後執行（等待 1 s），再執行 `tools/issue.py merge 215 --force`。
3. 合併後在主 tree 執行 3 個測試檔。`test_nflease.py` 用暫存的 `NF_LEASE_DIR`、假 herdr 與假播放程式，不操作正式租約，不送真的通知。
4. 用 `tools/nflease.py status` 只讀檢查正式租約。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 514 passed，`omniplay` 執行檔 17 passed（和合併前相同） |
| clippy | `cargo clippy --release --locked --all-targets -- -D warnings`（platform-merge） | exit 0 |
| 合併與 push | `tools/issue.py merge 215 --force` | `MERGED PR #215 (NF-LEASE-TRIAL) as c92d3c3; pushed main` |
| 租約工具 | `NF_LEASE_DIR=<暫存目錄> python3 -I tools/test_nflease.py` | `Ran 26 tests`，`OK` |
| 巡查 | `python3 -I tools/test_patrol.py` | `Ran 22 tests`，`OK` |
| hook | `python3 -I -B tools/hooks/test_display_guard.py` | `Ran 31 tests`，`OK` |
| 試用預設關閉 | `ls ~/.local/state/nfplay/`、`tools/nflease.py status` | 沒有 `trial.json` 與 `lease-trial.*`。`status` 沒有 `trial` 行 |
| 正式租約 | 同上 | USER-BROWSE 仍是原路持有者，`running` 的 PID 34592 不變。Disney+ 的租約不變 |

- 這次的 `load_max=18.61`，本機有不屬於本專案的負載。結果都通過門檻，依決定 79 採用。

## 沒有驗證的項目

- 真的第 2 路試播：照決定 90，由 qa 在 coordinator 確認方案路數、空位與使用者的觀賞狀態後才做。
- review 的 3 個建議：lead 決定下次改 `tools/nflease.py` 時處理。

## 交給 qa

- 只改工具。照 issue #214 的驗收條件。第 2 路要 lead 執行 `tools/nflease.py trial on` 才會啟用。
