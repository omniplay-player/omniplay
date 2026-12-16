# 測試報告：UX-NAV-BAR

- **Issue／PR：** issue #250，PR #257（head `1491841`）
- **Review：** PASS（issue #250 lead 留言）
- **合併 commit：** `8e5dab9`（`tools/issue.py merge 257`）
- **版號線：** v0.5.0
- **日期：** 2026-12-17
- **一起合併：** UX-HOME（PR #220，`1e670f4`）與 UX-DETAILS（PR #226，`52074cd`）。2 個 commit 都在 `1491841` 之內（`git merge-base --is-ancestor`）。依 lead 決定 107 第 4 項，不另外合併。報告見 `UX-HOME.md`、`UX-DETAILS.md`。

## 改動檔案（合併 commit 相對 main，含 3 個任務）

```
 docs/usage.md                                 | 164 +++++-
 src/bin/omniplay/commands/browse.rs           |  10 +-
 src/browse.rs                                 | 750 +++++++++++++++++---------
 src/browse_details.rs                         | 656 ++++++++++++++++++++++
 src/browse_home.rs                            | 722 +++++++++++++++++++++++++
 src/browse_nav.rs                             | 485 +++++++++++++++++
 src/catalog.rs                                | 198 ++++++-
 src/catalog_cache.rs                          |   7 +-
 src/disney_catalog.rs                         |   8 +-
 src/lib.rs                                    |   3 +
 src/netdelay.rs                               |   2 +-
 src/service.rs                                |  98 ++++
 tests/fixtures/browse/                        | 12 個檔
 22 files changed, 3288 insertions(+), 277 deletions(-)
```

## 檢查程序

1. 合併前確認 PR head 是 `1491841`。`git merge-tree` 對 main 沒有衝突。
2. 合併經 `tools/lowload.sh --max 99 --hold 1` 取得 `nfperf.lock` 後執行（等待 1 s），再執行 `tools/issue.py merge 257`。
3. 從 `../wt/platform-merge` 複製執行檔。它和合併 commit 只差 `AGENTS.md`，`src` 相同。
4. 用主 tree 的 `tools/headless.sh` 執行 `browse --fake tests/fixtures/browse`。暫時的 `HOME` 與 `XDG_*`，`OMNIPLAY_NO_AUDIO=1`。腳本第 1 個按鍵選設定檔。
5. 用 `tools/regress.sh` 比較新執行檔與 Y-JSC 合併後的結果。

## 結果

| 項目 | 指令或腳本 | 結果 |
|---|---|---|
| build、test、clippy | `tools/issue.py merge 257`（platform-merge） | 都通過。lib 632 passed，4 ignored，0 failed（Y-JSC 合併後 599）。`omniplay` 執行檔 19 passed。log `docs/test-reports/.merge-PR-257.log` |
| 合併與 push | 同上 | `MERGED PR #257 (UX-NAV-BAR) as 8e5dab9; pushed main` |
| 頂端列 9 項 | 截圖 `home.png` | 首頁、節目、電影、最新熱門、我的清單、我的頁面、按照語言瀏覽、搜尋 /、設定檔 P。沒有服務名稱 |
| 點頂端列 5 頁 | `tap=132,26`、`212`、`304`、`520`、`642` | 5 頁都在 0.6 秒內 ready，見下方 log |
| 頁面開詳細頁再返回 | 語言頁 `key=down;key=enter`，`key=escape` | 詳細頁開啟（`id=81112 kind=show`）。返回後仍在語言頁，焦點在原來的卡片 |
| 回首頁 | `tap=52,26` | `nav=home via=click`，`page=home shown` |
| log | 6 個腳本 | 結束碼都是 0。`panic` 0 行。`error`、`warn` 0 行（不算 `decode_errors=0`） |
| regress | `tools/regress.sh --bin <新> --base <前次>` | `summary pass=16 diff=0`。`load_max` 是 46.57，本機有不屬於本專案的負載，依決定 79 採用 |
| 執行檔大小 | `ls -l` | 改前 30383688 bytes，改後 30564832 bytes，多 181144 bytes |

點頂端列的 log（假資料的 `delay_ms` 是 500）：

```
t=4.051 nav=shows via=click      → t=4.552 page=shows ready ms=501 service=netflix rows=3（disney rows=1，16 ms）
t=7.050 nav=movies via=click     → t=7.552 page=movies ready ms=501 service=netflix rows=3（disney rows=1，17 ms）
t=10.051 nav=new via=click       → t=10.553 page=new ready ms=502 service=netflix rows=2
t=13.051 nav=my via=click        → t=13.551 page=my ready ms=500 service=netflix rows=1
t=16.051 nav=languages via=click → t=16.552 page=languages ready ms=500 service=netflix rows=2
```

## 沒有驗證的項目

- 真實服務的頁面：Netflix 與 Disney+ 的 `Source` 用預設（`Unsupported`），不送新的請求。Disney+ 的頁面在 UX-NAV-DSN（PR #261）。
- 只用按鍵在頂端列移動：platform 的按鍵腳本按鍵次數不對，開到別的頁面。功能的按鍵驗收以 PR #257 的 `run1` 為準。
