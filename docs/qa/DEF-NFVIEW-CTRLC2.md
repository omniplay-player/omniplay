# qa 報告：DEF-NFVIEW-CTRLC2

- **Issue：** issue #59（合併 `d7bffe5`）
- **版本：** main `871f318`（執行檔 13:02:50 build，含 `d7bffe5`）
- **日期：** 2026-12-14
- **執行環境：** 主 tree 的 `tools/headless.sh`。本機項目用 `--fake`（Sintel），不連 Netflix。SIGINT 用環境變數 `QA_TAG` 找出自己的 nfview PID 後送出。
- **結論：** PASS。本機項目（條件 1、2、3）與 Netflix 的條件 1 都通過。

## 本機結果

| 條件 | 結果 | 證據 |
|---|---|---|
| 1 play：2 次 SIGINT（間隔 10 ms） | PASS | 結束碼 130。第 1 次 `stopping: the license is released first`，第 2 次 `finishing license release`。之後 `engine finished via=exit`、`interrupted` |
| 2 play：3 次 SIGINT（間隔 3 ms） | PASS | 結束碼 130。印出 2 行提示後強制結束，沒有 `engine finished`。沒有 core |
| 1 browse：播放中 2 次 SIGINT | PASS | 結束碼 130。`play end id=95034000 via=Ctrl-C license released report_ms=4 release_ms=67`，之後 `interrupted; closing` |
| 3 play 按 q | PASS | 結束碼 0。`quit via=Q`，`engine finished via=exit` |
| 3 browse 按 q | PASS | 結束碼 0。`play end ... via=Q license released`，之後 `quit via=Q` |
| core dump | 沒有 | 測試前後 `coredumpctl list nfview` 的數量相同 |

play，2 次 SIGINT：

```
[nfview] stopping: the license is released first; press Ctrl-C twice more to quit now
[nfview] finishing license release; press Ctrl-C again to quit now
[testcontent] license end (no-auth proxy: no release request)
[play] engine finished via=exit report_ms=0 release_ms=13
interrupted
```

- 條件 4（單元測試）與 6（build、test、clippy）：platform 的測試報告是 lib 250 passed、0 failed。qa 沒有另外執行。
- 「關窗」：無頭環境沒有關窗的輸入方法，qa 沒有測。

## Netflix（條件 1）

- 15:13:03 在 G7-PLAY 租約內，經 `tools/nflease.py run --`。執行檔：主 tree main `4d596ea`。片名 81205851。
- 出現 `playing title` 後 15 s 送 1 次 SIGINT，10 ms 後再送 1 次。沒有送第 3 次。
- 結果：PASS。結束碼 130。`license ok` 與 `license released` 各 1 次。`nflease.py` 沒有 `LEASE WARN`。log 沒有 cookie、token、帶 query 的網址。

```
[nfview] stopping: the license is released first; press Ctrl-C twice more to quit now
[nfview] finishing license release; press Ctrl-C again to quit now
[events] engage position=13 ok
[events] stop position=13 ok
license released
interrupted
```

- 第 2 次只印提示，進度回報與 release 照常完成。

## 原始資料

`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/cc2.log` 與同目錄的 `cc2/`（本機，沒有 commit）。

## v0.3.0-rc.1 重測

- **版本：** v0.3.0-rc.1（`fff5da5`）
- **執行檔：** `~/.local/bin/nfview-rc` 與 `~/.local/bin/nfplay-rc`（`/home/foxdie/.local/opt/nfplay/v0.3.0-rc.1/`）
- **執行環境：** 主 tree 的 `tools/headless.sh`，聲音送 `nfnull`。只用公開測試內容與假資料。 Netflix 項目在 `RC-v0.3.0` 租約內（cc2，1 次 license）。
- **日期：** 2026-12-14 23:05（本機），23:39:59～23:40:19（Netflix）
- **結論：** PASS（條件 1～3，含 Netflix 的條件 1）。

| 項目 | 結果 | 證據 |
|---|---|---|
| 1 play：2 次 SIGINT（間隔 10 ms） | PASS | p2：結束碼 130。`stopping: the license is released first`、`finishing license release`、`engine finished via=exit`、`interrupted` |
| 2 play：3 次 SIGINT | PASS | p3：結束碼 130。2 行提示後強制結束 |
| 1 browse：播放中 2 次 SIGINT | PASS | b2：結束碼 130。`play end id=95034000 via=Ctrl-C license released report_ms=0 release_ms=6` |
| 3 play、browse 按 q | PASS | pq、bq 都結束碼 0。bq：`play end ... via=Q license released` |
| 1 Netflix：2 次 SIGINT（間隔 10 ms） | PASS | cc2：提示 2 行，`stop position=13 ok`，`license released`，結束碼 130 |
| core dump | 沒有 | `new_cores=0` |

原始資料：`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/rc030/`（本機，沒有 commit）。腳本是上一層的 `rc030.sh` 與 `r30-*.sh`。

原始資料：`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/nf30/` 與 `/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/nf30.log`（本機，沒有 commit）。租約紀錄見 `handoff/RC-v0.3.0-qa.md`。
