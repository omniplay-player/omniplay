# 測試報告：DEF-NEXT-START-POS

- **Issue／PR：** issue #291，PR #295（head `688d2a7`）
- **Review：** PASS（issue #291 lead 留言）
- **合併 commit：** `bc1b69c`（`tools/issue.py merge 295`）
- **版號線：** v0.5.0
- **日期：** 2026-12-17

## 改動檔案（合併 commit 相對 main）

```
 docs/catalog/api.md                  |  41 ++++++++++
 src/bin/omniplay/commands/browse.rs  |   3 +
 src/browse.rs                        | 147 ++++++++++++++++++++++++++++++++++-
 src/catalog.rs                       | 121 ++++++++++++++++++++++++++++
 src/netdelay.rs                      |  21 +++++
 src/player_next.rs                   |  16 ++--
 src/playreport.rs                    |  83 ++++++++++++++++++++
 src/service.rs                       |   6 ++
 tests/fixtures/postplay/README.md    |   7 ++
 tests/fixtures/postplay/episode.json |  54 +++++++++++++
```

自動換到下一集時，開始位置依序用 bookmark、服務的銜接位置（`postplay` 的 `seamlessStartMillis`）、0。播放開始後在背景讀這一集的 `postplay`。

## 檢查程序

1. 合併前確認 PR head 是 `688d2a7`。`git merge-tree` 對 main 沒有衝突。
2. 合併經 `tools/lowload.sh --max 99 --hold 1` 取得 `nfperf.lock` 後執行（等待 1 s），再執行 `tools/issue.py merge 295`。
3. 從 `../wt/platform-merge` 複製執行檔。它的 `src` 和合併 commit 相同。
4. 在合併的 log 中確認 PR #295 驗收 1、2 的單元測試。
5. 照 PR #295 驗收 3 執行 `browse --fake tests/fixtures/browse`。用主 tree 的 `tools/headless.sh`，暫時的 `HOME` 與 `XDG_*`，`OMNIPLAY_NO_AUDIO=1`。前次執行檔（DEF-NF-WEB-ORDER-SEARCH Redo 合併後）與新執行檔跑同一個腳本：`2:key=enter;4:key=slash;5:text=接力測試;8:key=down;9:key=enter;12:key=enter;55:key=escape;57:key=q`。
6. 用 `tools/regress.sh` 比較新執行檔與前次結果。

platform 沒有送 Netflix 的請求。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| build、test、clippy | `tools/issue.py merge 295`（platform-merge） | 都通過。lib 742 passed，4 ignored，0 failed（前次 736）。`omniplay` 執行檔 23 passed。log `docs/test-reports/.merge-PR-295.log` |
| 合併與 push | 同上 | `MERGED PR #295 (DEF-NEXT-START-POS) as bc1b69c; pushed main` |
| 驗收 1、2 | `postplay_parse`、`postplay_shapes`、`postplay_missing_fields`、`next_start_rule`、`postplay_passes_through`、`next_start_in_the_transition` | 都是 ok |
| 驗收 3：倒數結束換集（改後） | 上面的腳本 | `next: play episode=2 via=countdown`。`t=39.009 play end id=89000101 via=next license released`，同一個時間 `play next start=0 source=zero seamless_ms=-`。`t=39.483` 第 2 集 `license request`。轉場 `details_draws=0 list_draws=0`。`start position=0 ok` |
| 驗收 3：前次 | 同上 | 換集的順序與時間相近，沒有 `play next start` 行。第 2 集也從 0 開始 |
| log | 2 次執行 | 結束碼都是 0。`panic` 0 行 |
| regress | `tools/regress.sh --bin <新> --base <前次>` | `summary pass=16 diff=0`。`load_max` 是 12.07 |
| 執行檔大小 | `ls -l` | 前次 30884176 bytes，改後 30852976 bytes，少 31200 bytes |

- 假資料沒有 `postplay`，所以 fake 的換集一定是 `source=zero`。

## 沒有驗證的項目

- 驗收 5：真實服務的 `postplay` 請求與 `source=seamless` 的換集。由 qa 申請 Netflix 租約後實測。

## Redo：PR #302（2026-12-17）

- **PR：** PR #302（分支 `DEF-NEXT-START-POS-redo`，head `0b3ffae`），第 2 次 review PASS
- **合併 commit：** `1d50420`（`tools/issue.py merge 302`）

第 1 次 PASS 的 head `a5584a3` 在 `src/catalog.rs` 和 main 衝突（UX-CARD 的 `Catalog::current`），platform 退回 swe。swe 合併 main 後更新 PR。

### 改動檔案

```
 docs/catalog/api.md |  25 +++++++++++--
 src/catalog.rs      | 104 ++++++++++++++++++++++++++++++++++++++++++++++++----
```

`postplay` 改用 Falcor call：本文 `callPath`、3 個 `param`、`authURL`。網址加 `method=call` 與網頁版的查詢參數。get 的網址不變。

### 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| 合併前 | PR head、`git merge-tree` | head 是 `0b3ffae`，對 main 沒有衝突 |
| build、test、clippy | `tools/issue.py merge 302`（platform-merge） | 都通過。lib 762 passed，4 ignored，0 failed（前次 760）。`omniplay` 執行檔 23 passed。log `docs/test-reports/.merge-PR-302.log` |
| 合併與 push | 同上 | `MERGED PR #302 (DEF-NEXT-START-POS-redo) as 1d50420; pushed main` |
| 驗收 1 | `postplay_call_request`、`postplay_call_refresh_and_retry`、`postplay_parse`、`postplay_shapes`、`postplay_missing_fields` | 都是 ok |
| 驗收 2：fake 換集 | 和前次相同的腳本 | `next: play episode=2 via=countdown`。`t=39.081 play end ... license released`，`t=39.082 play next start=0 source=zero seamless_ms=-`，`t=39.561` 第 2 集 `license request`。`details_draws=0 list_draws=0`。結束碼 0，`panic` 0 行 |
| regress 第 1 次 | `tools/regress.sh --bin <新> --base <前次>`（前次是 PLAY-VOLUME-REMEMBER 合併後） | `summary pass=15 diff=1`。DIFF 是 `play.dropped_pct`（前次 0.00，這次 0.56）。`load_max` 是 48.92 |
| regress 第 2 次 | 依決定 79 重跑 1 次 | `summary pass=16 diff=0`。`load_max` 是 53.18 |
| 執行檔大小 | `ls -l` | 前次 30950656 bytes，改後 30952760 bytes，多 2104 bytes |

platform 沒有送 Netflix 的請求。

### 沒有驗證的項目

- 驗收 3：Netflix 帳號實測 `postplay` 的 call 與 `source=seamless` 的換集。由 qa 申請 Netflix 租約後實測。
