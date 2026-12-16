# 測試報告：UX-PLAYFLOW

- **Issue／PR：** issue #262，PR #268（head `16e3772`）
- **Review：** PASS（issue #262 lead 留言）
- **合併 commit：** `d95a8ac`（`tools/issue.py merge 268`）
- **版號線：** v0.5.0
- **日期：** 2026-12-17

## 改動檔案（合併 commit 相對 main）

```
 docs/usage.md         |  1 +
 src/browse_details.rs | 73 +++++++++++++++++++++++++++++++++++++++++++++++++++
```

`src/browse_details.rs` 只加 2 個測試。PR #268 的結論：基底已經符合 REQ-BRW-020、REQ-UX-006、010，不用改程式。

## 檢查程序

1. 合併前確認 PR head 是 `16e3772`。`git merge-tree` 對 main 沒有衝突。
2. 合併經 `tools/lowload.sh --max 99 --hold 1` 取得 `nfperf.lock` 後執行（等待 1 s），再執行 `tools/issue.py merge 268`。
3. 從 `../wt/platform-merge` 複製執行檔。它的 `src` 和合併 commit 相同。
4. 改前（DEF-BRW-VWHEEL 合併後）與改後的執行檔跑同一個 `--fake` 腳本。用主 tree 的 `tools/headless.sh`，暫時的 `HOME` 與 `XDG_*`。2 份 log 去掉時間與路徑後比較。
5. 用 `tools/regress.sh` 比較新執行檔與前次結果。

腳本：`2:key=enter;4:key=right;4.3:key=right;4.6:key=right;4.9:key=right;5.5:key=enter;7:tap=1086,92;8:key=down;8.3:key=right;8.6:key=right;9:key=enter;11:tap=60,400;12:key=enter;14:key=escape;15:key=q`

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| build、test、clippy | `tools/issue.py merge 268`（platform-merge） | 都通過。lib 674 passed，4 ignored，0 failed（前次 672）。`omniplay` 執行檔 20 passed。log `docs/test-reports/.merge-PR-268.log` |
| 合併與 push | 同上 | `MERGED PR #268 (UX-PLAYFLOW) as d95a8ac; pushed main` |
| 執行檔 | `cmp` | 和 DEF-BRW-VWHEEL 合併後的執行檔相同（30665328 bytes） |
| 「繼續觀看」第 5 張按 `Enter` | `focus row=0 col=4`，`key=enter` | `page=details open id=81030`，沒有 `play request` |
| 關閉按鈕 | `tap=1086,92` | `page=home back top=0`，焦點回到 `row=0 col=4` |
| 點詳細頁外面 | `tap=60,400` | `page=home back top=0`，焦點回到 `row=1 col=2` |
| `Esc` | `key=escape` | `page=home back top=0`，焦點回到 `row=1 col=2` |
| 改前與改後的 log | 同一個腳本 | 去掉時間與路徑後相同。結束碼都是 0，`panic` 0 行 |
| regress | `tools/regress.sh --bin <新> --base <前次>` | `summary pass=16 diff=0`。`load_max` 是 24.13 |

## 沒有通過的項目

- REQ-BRW-022 (4)：電影播完後沒有在 2 秒內回到詳細頁，畫面停在最後一格。PR #268 標 [待觀察]，改前也是 FAIL。處理方式由 lead 決定（PR #268「REQ-BRW-022 (4) 沒有通過」一節）。

## 沒有驗證的項目

- 播放、返回、`Esc` 與 `Q` 的項目（REQ-BRW-022 (1)～(3)、REQ-BRW-024）：執行檔和改前相同，不重測。以 PR #268 的結果為準。
