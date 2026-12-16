# 測試報告：TD-MSV-LAZY

- **Issue／PR：** issue #256，PR #258（head `d4f485f`）
- **Review：** 重審 PASS（`d4f485f`，issue #256 lead 留言）。第 1 次 PASS 的 head 是 `3ee388a`，UX-NAV-DSN 合併後和 main 衝突，swe 合併 main 後重審
- **合併 commit：** `ab54def`（`tools/issue.py merge 258`）
- **版號線：** v0.5.0
- **日期：** 2026-12-17

## 改動檔案（合併 commit 相對 main）

```
 src/bin/omniplay/commands/browse.rs | 106 +++++++++++++++++++++++++++++++++---
```

## 檢查程序

1. 合併前確認 PR head 是 `d4f485f`。`git merge-tree` 對 main 沒有衝突。
2. 合併經 `tools/lowload.sh --max 99 --hold 1` 取得 `nfperf.lock` 後執行（等待 1 s），再執行 `tools/issue.py merge 258`。
3. 從 `../wt/platform-merge` 複製執行檔。它的 `src` 和合併 commit 相同。
4. 照 PR #258 的 AC2、AC3 執行真的 `browse`（沒有 `--fake`）：
   - 暫時的 `HOME` 與 `XDG_*`，裡面沒有登入資料，所以不會送請求。
   - `services.json` 是 `{"netflix":{"enabled":false},"disney":{"enabled":false}}`。
   - 用主 tree 的 `tools/headless.sh` 加 `strace -f -e trace=connect`，計算 `AF_INET` 的 connect 次數。
5. 用 `tools/regress.sh` 比較新執行檔與前次結果（UX-PLAYFLOW 合併後）。

## 結果

| 項目 | 執行檔與腳本 | 結果 |
|---|---|---|
| build、test、clippy | `tools/issue.py merge 258`（platform-merge） | 都通過。lib 674 passed，4 ignored，0 failed。`omniplay` 執行檔 23 passed（前次 20）。3 個 `netflix_*` 新測試都 ok。log `docs/test-reports/.merge-PR-258.log` |
| 合併與 push | 同上 | `MERGED PR #258 (TD-MSV-LAZY) as ab54def; pushed main` |
| 改前：Netflix 停用 | 改前的執行檔，`3:key=q` | 結束碼 1：啟動時讀 Netflix 登入資料失敗，程式結束（`No such file or directory`） |
| 改後：Netflix 停用 | 新執行檔，`3:key=q` | 結束碼 0。`service=netflix removed: not started`。`AF_INET` connect 0 次 |
| 改後：加回 Netflix | `2:key=a;3:key=enter;6:key=escape;7:key=q` | 結束碼 0。加回後第 1 次使用才連線：沒有登入資料，開啟重新登入畫面（`relogin open service=netflix`）。`AF_INET` connect 0 次。`services.json` 的 netflix 變成 `"enabled": true` |
| log | 上面 3 次 | `panic` 0 行 |
| regress | `tools/regress.sh --bin <新> --base <前次>` | `summary pass=16 diff=0`。`load_max` 是 22.93 |
| 執行檔大小 | `ls -l` | 前次 30665328 bytes，改後 30667176 bytes，多 1848 bytes |

- 暫時目錄沒有 Disney+ 的登入資料，所以 log 是 `services netflix`。PR #258 的 log 有 `service=disney logged in: added`，和這裡的環境不同。

## 沒有驗證的項目

- 有登入資料時，加回 Netflix 後的第 1 次連線：platform 不使用登入資料，不送 Netflix 請求。由 qa 實測。
