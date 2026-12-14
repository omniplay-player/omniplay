# qa 報告：DEF-BROWSE-CTRLC

- **Issue：** issue #61（合併 `1f5778f`）
- **版本：** main `fc038c2`（執行檔 13:16:30 build，含 `1f5778f`）
- **日期：** 2026-12-14
- **執行環境：** 主 tree 的 `tools/headless.sh`。本機項目用 `--fake`（Sintel），browse 加 `--fake-delay-ms 0`。SIGINT 用環境變數 `QA_TAG` 找出自己的 nfview PID 後送出。
- **結論：** 本機項目 PASS。Netflix 實測時，取消發生在取得 license 之前，不算 Netflix 驗收（lead 決定：不重試）。

## 本機結果

| 項目 | 結果 | 證據 |
|---|---|---|
| 1 準備播放中 2 次（`play prepare` 後 0.2 s，間隔 0.2 s） | PASS | 結束碼 130。`play cancel ... via=Ctrl-C`、`waiting for a cancelled playback start to end`、`finishing license release`，之後 `play end id=95034000 via=cancel license released release_ms=314` |
| 2 準備播放中 3 次 | PASS | 間隔 0.05、0.02、0.005 s 各 1 次：結束碼 130，第 3 次強制結束，沒有 `play end`。間隔 0.2 s 時，release 在第 3 次之前完成（`release_ms=23`），有 `play end ... license released`，結束碼 130 |
| 3 browse 播放中 2 次 | PASS | 結束碼 130。`play end ... via=Ctrl-C license released` |
| 3 browse 播放中 3 次（間隔 10 ms） | PASS | 結束碼 130。release 只要 7 ms，在第 3 次之前完成，有 `license released` |
| 3 play 播放中 2 次、3 次（間隔 1 ms） | PASS | 都是結束碼 130。2 次時有 `engine finished via=exit`。3 次時強制結束 |
| play 啟動中 2 次（啟動 0.3 s 後） | PASS | 結束碼 130。提示是啟動中的 `the start is stopped, the license is released first`，之後 `engine finished via=interrupted release_ms=244` |
| 3 按 q | PASS | play：結束碼 0，`engine finished via=exit`。browse：結束碼 0，`play end ... via=Q license released` |
| core dump | 沒有 | 測試前後 `coredumpctl list nfview` 的數量相同 |

準備播放中 2 次：

```
[browse] t=3.000 play prepare id=95034000
[browse] stopping: the playback start is cancelled, its license is released first; press Ctrl-C twice more to quit now
[browse] t=3.248 play cancel id=95034000 via=Ctrl-C
[browse] t=3.248 waiting for a cancelled playback start to end
[browse] finishing license release; press Ctrl-C again to quit now
[browse] t=3.922 play end id=95034000 via=cancel license released report_ms=0 release_ms=314
[browse] t=3.248 interrupted; closing
```

- platform 沒有測到 play 啟動中的分支（`the start is stopped`）。qa 在啟動 0.3 s 後送出，測到了這個分支。
- 單元測試與 build：platform 的測試報告是 lib 255 passed、0 failed。qa 沒有另外執行。

## Netflix

- 16:18:21 在 G7-PLAY 租約內，經 `tools/nflease.py run --`。主 tree main `e4261ef`。開啟第 1 排第 1 部影集，第 8 秒 Enter，`play prepare` 後 1.5 s 送 1 次 SIGINT，0.2 s 後再送 1 次。
- 結果：結束碼 130，沒有 core。`license ok` 0 次，所以這次不是「license 已取得後取消」的情況。

```
[browse] stopping: the playback start is cancelled, its license is released first; press Ctrl-C twice more to quit now
[browse] t=9.628 play cancel id=81609156 via=Ctrl-C
[browse] t=9.628 waiting for a cancelled playback start to end
[browse] t=9.728 play start position id=81609156 start_s=578 (bookmark)
[browse] t=9.799 play end id=81609156 via=cancel license released report_ms=0 release_ms=70
[browse] t=9.628 interrupted; closing
[browse] finishing license release; press Ctrl-C again to quit now
```

- 觀察：沒有取得 license 時，`play end` 行仍寫 `license released`。這行的意思是結束流程完成，不代表伺服器釋放了 license。

## 原始資料

`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/cc3.log` 與同目錄的 `cc3/`（本機，沒有 commit）。
