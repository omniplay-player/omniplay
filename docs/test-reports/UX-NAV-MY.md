# 測試報告：UX-NAV-MY

- **Issue／PR：** issue #305，PR #306（head `1c0e341`）
- **Review：** PASS（issue #305 lead 留言）
- **合併 commit：** `063d630`（`tools/issue.py merge 306`）
- **版號線：** v0.5.0
- **日期：** 2026-12-17

## 改動檔案（合併 commit 相對 main）

```
 docs/catalog/api.md                 |  15 +++++
 src/bin/omniplay/commands/browse.rs |  14 ++++
 src/catalog.rs                      | 131 ++++++++++++++++++++++++++++++++++++
 tests/fixtures/browse/gen-pages.py  |  12 +++-
 tests/fixtures/browse/page-my.json  |  46 ++++++-------
```

Netflix「我的清單」頁顯示首頁 `context` 為 `queue` 那一排（REQ-UX-060）。首頁已在快取時不送新的請求。沒有 `queue` 排時是空的頁面。`NetflixLogin` 加上 `pages`、`page` 的轉送（Scope 以外，lead 同意）。

## 檢查程序

1. 合併前確認 PR head 是 `1c0e341`。`git merge-tree` 對 main 沒有衝突。
2. 合併經 `tools/lowload.sh --max 99 --hold 1` 取得 `nfperf.lock` 後執行（等待 1 s），再執行 `tools/issue.py merge 306`。
3. 從 `../wt/platform-merge` 複製執行檔。它的 `src`、`tests`、`Cargo.*` 和合併 commit 相同。
4. 照 issue #305 驗收 2 執行 `browse --fake tests/fixtures/browse`。用主 tree 的 `tools/headless.sh`，暫時的 `HOME` 與 `XDG_*`，`OMNIPLAY_NO_AUDIO=1`，`NFVIEW_UI_LAYOUT=1`。腳本：`2:key=enter;4:tap=408,26;6:shot=…;7:click=0,0;9:shot=…;10:key=escape;11:shot=…;12:key=q`。
5. 用 `tools/regress.sh` 比較新執行檔與前次結果（DEF-NEXT-START-POS Redo 合併後）。

platform 沒有送 Netflix 或 Disney+ 的請求。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| build、test、clippy | `tools/issue.py merge 306`（platform-merge） | 都通過。lib 766 passed，4 ignored，0 failed（前次 762）。`omniplay` 執行檔 23 passed。log `docs/test-reports/.merge-PR-306.log` |
| 合併與 push | 同上 | `MERGED PR #306 (UX-NAV-MY) as 063d630; pushed main` |
| 驗收 1 | `my_list_is_home_queue_row`、`my_list_without_queue_row_is_empty`、`my_list_fetches_home_when_not_cached`、`my_list_far_row_filled_once` | 都是 ok |
| 轉送 | `netflix_removed_no_connect_until_used`、`netflix_first_use_network_failure_retries` | 都是 ok |
| 驗收 2：開頁 | 點頂端列「我的清單」 | `t=4.037 nav=my via=click`。Netflix `page=my ready ms=500 ... rows=1`（fake 延遲 500 ms）。「之後的版本提供」0 行 |
| 驗收 2：詳細頁 | 點第 1 張卡片 | `page=details open id=81082 kind=show`。81082 是假資料首頁 `queue` 排（26 部）的第 1 部 |
| 驗收 2：`Esc` | 按 `Esc` 後截圖 | 頂端列「我的清單」反白，畫面是 Netflix「我的清單」排與 Disney+「片單」排。log 這一行是 `page=home back top=0` |
| log | 1 次執行 | 結束碼 0。`panic` 0 行 |
| regress | `tools/regress.sh --bin <新> --base <前次>` | `summary pass=16 diff=0`。`load_max` 是 50.89 |
| 執行檔大小 | `ls -l` | 前次 30952760 bytes，改後 30954432 bytes，多 1672 bytes |

## 沒有驗證的項目

- 驗收 4：用 Netflix 帳號確認：這一頁的片和首頁「我的清單」排相同。由 qa 實測，不播放。
