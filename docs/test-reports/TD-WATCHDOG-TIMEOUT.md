# 測試報告：TD-WATCHDOG-TIMEOUT

- **Issue／PR：** issue #1026，PR #1028（head `ac9c7303`）
- **Review：** PASS（PR #1028，head `ac9c7303`）
- **合併 commit：** `4af03c3b`（`tools/issue.py merge 1028`）
- **日期：** 2026-12-27

## 改動檔案

```
 tools/systemd/omniplay-watchdog.service | 2 +-
1 file changed, 1 insertion(+), 1 deletion(-)
```

## 結果

| 項目 | 結果 |
|---|---|
| CI（head `ac9c7303`） | linux SUCCESS，arch SUCCESS，regress-index SUCCESS，windows SUCCESS |
| build、test、clippy | 都通過。lib 2084 passed，8 ignored，0 failed。log `docs/test-reports/.merge-PR-1028.log` |
| regress | 不跑（決定 191，沒有改到播放、解碼、CDM 路徑） |
| 合併與 push | `MERGED PR #1028 (TD-WATCHDOG-TIMEOUT) as 4af03c3b; pushed main` |

## 後續動作

- 已安裝的 watchdog unit 還是舊值（`TimeoutStartSec` 120）。
- 由 coordinator 依 watchdog 的安裝文件更新已安裝的 unit。
- 更新後執行 `systemctl --user daemon-reload`，新值（240）才生效。
- `tools/patrol.py` 第 192 行的註解仍寫 120。下次改這個檔時改。
