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
