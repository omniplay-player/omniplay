# 測試報告：DEF-BRW-VWHEEL

- **Issue／PR：** issue #264，PR #267（head `5dab4ad`）
- **Review：** PASS（issue #264 lead 留言）
- **合併 commit：** `7402a2c`（`tools/issue.py merge 267`）
- **版號線：** v0.5.0
- **日期：** 2026-12-17

## 改動檔案（合併 commit 相對 main）

```
 docs/usage.md         |  22 ++-
 src/browse.rs         | 458 ++++++++++++++++++++++++++++++++++++++++----------
 src/browse_details.rs |   2 +-
 src/browse_home.rs    |  24 ++-
 src/browse_nav.rs     |   6 +-
```

## 檢查程序

1. 合併前確認 PR head 是 `5dab4ad`。`git merge-tree` 對 main 沒有衝突。
2. 合併經 `tools/lowload.sh --max 99 --hold 1` 取得 `nfperf.lock` 後執行（等待 1 s），再執行 `tools/issue.py merge 267`。
3. 從 `../wt/platform-merge` 複製執行檔。它的 `src` 和合併 commit 相同。
4. 跑 PR #267 驗收 1 的腳本 `accept.sh`。只改暫時目錄：`HOME` 與 `XDG_*` 都放在 platform 的 scratchpad，`OMNIPLAY_NO_AUDIO=1`。用主 tree 的 `tools/headless.sh` 執行 `browse --fake tests/fixtures/browse`。
5. 用 `tools/regress.sh` 比較新執行檔與前次結果（TD-SUB-TWTERMS 合併後）。

## 結果

| 項目 | 腳本的步驟 | 結果 |
|---|---|---|
| build、test、clippy | `tools/issue.py merge 267`（platform-merge） | 都通過。lib 672 passed，4 ignored，0 failed（前次 667）。`omniplay` 執行檔 20 passed。log `docs/test-reports/.merge-PR-267.log` |
| 合併與 push | 同上 | `MERGED PR #267 (DEF-BRW-VWHEEL) as 7402a2c; pushed main` |
| 滑鼠在卡片上，往下 3 格 | `hover=400,500`，`wheel=-1` 3 次 | `scroll` 40、80、120。焦點 `row=0 col=2` 不變，`left=0` 不變 |
| 滑鼠在排外，往下 3 格 | `hover=1200,80`，`wheel=-1` 3 次 | `scroll` 160、200、240。焦點不變 |
| 第 1 排捲出畫面 | `wheel=-8` | `scroll=560` 時 `focus row=2 col=2 via=wheel` |
| 捲出後按右鍵 | `key=right` | `focus row=2 col=3`。頁面不跳回，下一格從 `scroll=560` 往上 |
| 往上捲 | `wheel=14` | `scroll=80` 時 `focus row=0 col=3 via=wheel`，到 `scroll=0` 停止 |
| 頂端列「節目」頁 | `key=enter`，`wheel=-4` | `nav=shows`，`scroll` 40、80、120、160 |
| log | 同上 | 結束碼 0。`panic`、`error`、`warn` 0 行（不算 `decode_errors=0`） |
| regress | `tools/regress.sh --bin <新> --base <前次>` | `summary pass=16 diff=0`。`load_max` 是 20.50 |
| 執行檔大小 | `ls -l` | 前次 30663560 bytes，改後 30665328 bytes，多 1768 bytes |

結果的數字和 PR #267 驗收 1 的表相同。

## 沒有驗證的項目

- 真實滑鼠的捲動量：無頭顯示用 `wheel=` 腳本送 `Line` 事件，每格 40 點。實體滑鼠或觸控板送 `Point` 事件時的手感，由 qa 實測。
