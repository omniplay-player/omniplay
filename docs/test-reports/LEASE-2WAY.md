# 測試報告：LEASE-2WAY

- **Issue／PR：** issue #229，PR #230（head `5817487`）
- **Review：** PASS（issue #229 lead 留言）
- **合併 commit：** `1edd600`（`tools/issue.py merge 230 --force`，lead 核准，只豁免版本範圍）
- **版號線：** 工具，不在 v0.4.0 目標內
- **日期：** 2026-12-16

## 改動檔案（PR 相對 `4bf9ce2`）

```
 handoff/NETFLIX-SESSION.md        |  36 +++++
 tools/hooks/display_guard.py      |   4 +-
 tools/hooks/test_display_guard.py |  11 ++
 tools/nflease.py                  | 168 ++++++-----
 tools/patrol.py                   |  12 +-
 tools/test_nflease.py             | 250 +++++++++++++++-
 tools/test_patrol.py              |  22 ++
```

每個服務有 2 路租約。Netflix 第 2 路的條件改成原路持有者的任務 ID 以 `USER-` 開頭。Disney+ 加第 2 路（`--service disney --slot trial`），預設關閉。Disney+ 的 `PlayError::Quota` 照 E123 的規則封鎖。

## 檢查程序

1. 合併前確認 PR head 是 `5817487`。
2. 合併經 `tools/lowload.sh --max 99 --hold 1` 取得 `nfperf.lock` 後執行（等待 1 s）。第 1 次執行沒有 `--force`，版本範圍檢查拒絕。lead 核准後加 `--force` 再執行。
3. 合併後在主 tree 執行 3 個工具測試。`test_nflease.py` 用暫時的 `NF_LEASE_DIR`、假 herdr、假播放程式。
4. 這個 PR 只改 `tools/` 與 `handoff/`，執行檔的程式碼沒有改，所以不跑 regress 與 `--fake` 實測。
5. 沒有發真租約，沒有播放，沒有寫 `~/.local/state/nfplay/`。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build、test、clippy | `tools/issue.py merge 230 --force`（platform-merge） | 都通過。lib 553 passed，3 ignored，0 failed。`omniplay` 執行檔 19 passed。log `docs/test-reports/.merge-PR-230.log` |
| 合併與 push | 同上 | `MERGED PR #230 (LEASE-2WAY) as 1edd600; pushed main` |
| 租約工具 | `NF_LEASE_DIR=<暫時目錄> python3 -I tools/test_nflease.py` | `Ran 32 tests in 75.009s`，OK（合併前 26） |
| patrol | `python3 -I tools/test_patrol.py` | `Ran 23 tests`，OK（合併前 22） |
| hook | `python3 -B tools/hooks/test_display_guard.py` | `Ran 32 tests`，OK（合併前 31） |

- `load_max=24.45`，本機有不屬於本專案的負載。依決定 79 採用。

## 合併後的狀態

- 正式狀態的 Netflix 第 2 路是開啟（`trial.json`）。原路由 `USER-` 任務持有時，lead 可以發 Netflix 第 2 路。
- Disney+ 第 2 路是關閉。lead 執行 `tools/nflease.py trial on --service disney` 才開啟。

## 沒有驗證的項目

- 真實的 Disney+ 同時播放數超過上限：只用假播放程式印出 `PlayError::Quota` 的訊息驗證。
- 真實的 2 路同時播放：由 qa 在 lead 發租約後實測。
