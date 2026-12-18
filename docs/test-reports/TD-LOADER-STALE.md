# 測試報告：TD-LOADER-STALE

- **Issue／PR：** issue #366，PR #368（head `be052342`）
- **Review：** PASS（issue #366 lead 留言）
- **合併 commit：** `02007671`（`tools/issue.py merge 368`）
- **版號線：** v0.6.0（pm 在 `f7999507` 加進目標任務）
- **日期：** 2026-12-18

## 改動檔案（合併 commit 相對 main）

```
 docs/usage.md |   3 +-
 src/browse.rs | 263 +++++++++++++++++++++++++++++++++++++++++++++++-----------
```

Loader 的等待中排請求，在換頁、切設定檔、離開選片畫面時清掉，log 印 `loader drop stale rows=<數目>`。已在執行的請求不受影響。排請求行尾的 ` queued` 改成照 Loader 實際的排隊判斷。

## 檢查程序

1. 合併前確認 PR head 是 `be052342`，分支的基底是新歷史（`c895a66` 是它的祖先）。`git merge-tree` 對 main 沒有衝突。PR 的 Actions（`linux`、`windows`）都通過。
2. 第 1 次執行 `tools/issue.py merge 368` 時，版本範圍檢查擋下：任務不在 0.6.0 的目標任務。lead 決定不用 `--force`。pm 在 `f7999507` 加進目標任務後，再執行 1 次。
3. 合併前確認 `git log origin/main..main` 的作者都是 `wusung`。
4. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 368`。
5. 從 `../wt/platform-merge` 複製執行檔。它的 `src`、`tests`、`Cargo.*` 和合併 commit 相同。
6. 用新執行檔執行 PR 的 headless 腳本 1 次：
   - 指令加主 tree 的 `tools/headless.sh`，設 `NFVIEW_UI_LAYOUT=1` 與 `OMNIPLAY_NO_AUDIO=1`。
   - 用暫時的 `HOME` 與 4 個 XDG 變數。假資料是 `tests/fixtures/browse`。
   - 設 `NFVIEW_INJECT_NET_DELAY=0:5000:3000:catalog.netflix`，每個排請求多等 3000 ms。
   - 腳本：t=6.00 起每 30 ms 1 個按鍵，排 0、1、2 各按右鍵 11 次，排之間按下鍵。t=7.08 點「節目」，t=11 點「首頁」。t=11.5 與 11.6 按下鍵，t=12 按右鍵，t=17 按 `q`。
7. 用 `tools/regress.sh` 比較新執行檔與前次結果（DEF-NF-PINOT-GATE 第 2 步合併後）。

只用假資料。platform 沒有送服務的請求。

## 結果

第 6 步的 log：

```
[browse] t=6.274 row=0 request from=20 ahead=9
[netdelay] catalog.netflix row waits 3000 ms at 6.375s
[browse] t=6.640 row=1 request from=20 ahead=9
[netdelay] catalog.netflix row waits 3000 ms at 6.741s
[browse] t=6.990 row=2 request from=20 ahead=9 queued
[browse] t=7.140 page=shows open services=netflix,disney
[browse] t=7.140 loader drop stale rows=1
[browse] t=9.774 row=0 loaded from=20 count=6 ms=3500 total=26 next=- left=7 col=11
[browse] t=10.141 row=1 loaded from=20 count=45 ms=3501 total=65 next=65 left=7 col=11
[browse] t=11.057 page=home shown
[browse] t=11.607 row=2 request from=20 ahead=8
[netdelay] catalog.netflix row waits 3000 ms at 11.708s
[browse] t=15.108 row=2 loaded from=20 count=40 ms=3500 total=60 next=- left=8 col=12
```

判讀：

- 排 0、1 開始執行，各有 1 行 `row waits`。排 2 排隊，行尾有 ` queued`。
- 換到「節目」頁時，同一個時間印 `loader drop stale rows=1`。
- 排 0、1 在 t=9.774 與 t=10.141 到達，名額空出。到 t=11.607 前，沒有排 2 的 `row waits`，排 2 的舊請求沒有執行。
- 回到首頁，焦點移到排 2 後，排 2 再送 1 次請求，在 t=15.108 到達。

| 驗收條件 | 結果 |
|---|---|
| 1. 單元測試 | `stale_rows_dropped_at_page_switch`、`stale_rows_dropped_at_profile_switch`、`stale_rows_dropped_when_leaving`、`loader_current_not_queued`、`queued_suffix_from_loader`、`prefetch_two_requests_at_once` 都是 ok |
| 2. headless | 見上方。結束碼 0，`panic` 0 行 |
| 3. build、test、clippy | 都通過。lib 879 passed，4 ignored，0 failed（前次 875）。`omniplay` 執行檔 24 passed。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-368.log` |
| 3. regress | `summary pass=16 diff=0`。`load_max` 是 13.24 |
| 3. PR 的 Actions | `linux` pass（3m16s），`windows` pass（2m8s） |
| 合併與 push | `MERGED PR #368 (TD-LOADER-STALE) as 02007671; pushed main`。作者都是 `wusung` |
| 執行檔大小 | 前次 31291440 bytes，改後 31300600 bytes |

issue 寫的延遲設定 `0:5000:1` 每個請求只多 1 ms，無法讓 3 排同時排隊。所以 PR 與 platform 都改用 3000 ms。

## 其他

- review 的 N1（`App::say` 沒有清 `req_lines`，少數情況 ` queued` 接錯行）：lead 決定下一個改 `src/browse.rs` 的 Loader 或 log 的任務順手修正。
- swe-186 的 worktree 已刪除（分支保留）。它的 scratchpad 沒有 build 產物，不用清理。
