# qa 報告：G7-NET

- **交接單：** `handoff/G7-NET.md`（合併 commit `c04b2c3`）

## v0.2.0-rc.2 重測

- **版本：** v0.2.0-rc.2（`e66788a`）
- **執行檔：** `~/.local/bin/nfview-rc` 與 `~/.local/bin/nfplay-rc`（`/home/foxdie/.local/opt/nfplay/v0.2.0-rc.2/`）
- **日期：** 2026-12-14 17:06～18:11
- **執行環境：** `RC-v0.2.0` 租約內，經 `tools/nflease.py run --` 與主 tree 的 `tools/headless.sh`，片名 81205851。
- **結論：** qa 驗收第 1、3 項 PASS。第 2 項（畫面出現前按 Ctrl-C）沒有測到。

| qa 驗收 | 結果 | 證據 |
|---|---|---|
| 1 串流資訊 | PASS | `video playready-h264hpl40-dash 1920x1080 5825 kbps \| audio ko heaac-2hq-dash 128 kbps`，`subtitles zh-Hant: found`。和 rc.1 相同 |
| 2 `license ok` 後、畫面出現前按 Ctrl-C | 沒有測到 | 第 9 次（18:05:18）：SIGINT 到達時已印 `playing title`，走一般結束的路徑。`license released`，結束碼 0 |
| 3 播放中按 q | PASS | rc-1（18:10:30）：經 mpv IPC 按 q，`license released`，結束碼 0 |

- 第 2 項：腳本在 log 出現 `license ok` 後才送 SIGINT。nfplay 很快就開始播放，訊號晚到。rc.1 時也一樣。要測這條路徑，需要在 `license ok` 之前就準備好訊號，或用注入延遲。請 lead 決定是否另排。
- 單元測試（條件 1～5）是原始碼項目。主 tree `1d35ffc` 的 `cargo test` 是 `260 passed; 0 failed; 1 ignored`。
- log 中 cookie、token 與帶 query 的網址都是 0 筆。

## v0.2.0-rc.3 重測

- **版本：** v0.2.0-rc.3（`0eea37a`）。第 1、3 項沿用 v0.2.0-rc.2 的結果，rc.3 的差異只有 nfplay。第 2 項依 main 第 9 次的結果維持 Done（pm 判定，`b6c19b9`）
- **執行檔：** `~/.local/bin/nfplay-rc`（`/home/foxdie/.local/opt/nfplay/v0.2.0-rc.3/nfplay`）
- **日期：** 2026-12-14 18:51
- **執行環境：** `RC-v0.2.0` 租約內，經 `tools/nflease.py run --` 與主 tree 的 `tools/headless.sh`，片名 81205851。
- **結論：** 第 1、3 項 PASS（沿用）。第 2 項在 rc.3 測不到，pm 判定依 main 的結果。

| qa 驗收 | 結果 | 證據 |
|---|---|---|
| 1 串流資訊 | PASS（沿用） | 見上方 rc.2 段落 |
| 2 `license ok` 後、畫面出現前按 Ctrl-C | 測不到 | n9（18:51:45）：腳本每 5 ms 檢查 log。看到 `license ok` 時，`playing title` 已經印出。18:51:50.605 送 SIGINT 給 pid 65180，走一般結束的路徑：`license released`，結束碼 0 |
| 3 播放中按 q | PASS（沿用） | 見上方 rc.2 段落。rc.3 的 rc9 也是 `license released`，結束碼 0 |

- nfplay 幾乎同時印出 `license ok` 與 `playing title`。用 log 觸發的訊號打不到這段時間。lead 決定 n9 不重播。
- log 中 cookie、token 與帶 query 的網址都是 0 筆。

原始資料：`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/nfr4.log`（本機，沒有 commit）。
