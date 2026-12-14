# qa 報告：G7-PLAY

- **Issue／PR：** issue #21，PR #26
- **版本：** v0.2.0-rc.3（`0eea37a`）。第 1～6、8、9 次沿用 v0.2.0-rc.2（`e66788a`）的結果，rc.3 的差異只有 nfplay。第 7 次在 rc.3 測
- **執行檔：** `~/.local/bin/nfview-rc`。第 1～6、8 次是 `/home/foxdie/.local/opt/nfplay/v0.2.0-rc.2/nfview`，第 7 次是 `/home/foxdie/.local/opt/nfplay/v0.2.0-rc.3/nfview`。第 9 次用 `nfplay-rc`（rc.2）
- **日期：** 2026-12-14 17:06～19:15
- **執行環境：** `RC-v0.2.0` 租約內，經 `tools/nflease.py run --` 與主 tree 的 `tools/headless.sh`，聲音送 `nfnull`。片名 81205851。
- **結論：** PASS（REQ-PLAY-001、080、084、090、091、092、114）。

## 結果

| REQ | 結果 | 證據 |
|---|---|---|
| 001 片名 | PASS | 第 1 次（17:06:20）：`manifest ok`、`license ok: 2 usable key(s)`、`playing title 81205851`、`[engine] output latency 21.2 ms`。第 1 個畫面在 0.919 s。第 20 秒 `Q`，`license released` |
| 001 網址 | PASS | 第 2 次（17:11:52）：用 `/watch/81205851` 網址。第 1 個畫面在 0.613 s。第 20 秒 `Q`，`license released` |
| 080 E123 | PASS | 第 3 次（17:17:25，使用者在其他裝置播放）：畫面顯示「同時播放的名額已滿（E123），無法播放。請停止其他裝置上的播放，等 2 分鐘後再重新播放。」沒有重試按鈕。腳本照停止條件 return 租約 |
| 080 名額空出後 | PASS | 續租後第 3 次（17:35:28）：啟動到 `playing title` 5.25 s，到第 1 個畫面 6.11 s |
| 084 網路中斷 | PASS | 第 6 次（17:52:19，`NFVIEW_INJECT_NET_ERR=20:30:media`）：音訊、影片各重試 3 次。畫面訊息「網路中斷，已暫停播放。請檢查網路後按播放繼續。」按播放後在 18.244 s 重連，`resume_ms=294`。`license released` |
| 090 Ctrl-C | PASS | 續租後第 3 次：`playing title` 後 15 s 送 1 次 SIGINT。`[nfview] stopping: the license is released first`，`license released`，結束碼 130 |
| 090 SIGTERM | PASS | 第 4 次（17:40:55）：同上的提示，`license released`，結束碼 130 |
| 090 `Q` | PASS | 第 1、2、5、6、8 次都是 `license released` |
| 090 nfplay | PASS | 第 9 次（18:05:18）：`nfplay-rc`，`license released`，結束碼 0 |
| 091 片尾 | PASS | 第 5 次（17:46:22）：第 8 秒 `seek=4411`，`frame_ms=248 resume_ms=272`。`[engine] end of stream at 4431.296s; the last frame stays`。第 45 秒 `Q`，`license released` |
| 092 release 失敗 | PASS | 第 7 次（rc.3，19:13:29，`NFVIEW_INJECT_NET_ERR=60:600:msl`）：第 70 秒 `Q`，`license release failed: release request failed: injected network error (msl)`。19:14:45 結束，按 `Q` 後約 1 s，結束碼 0 |
| 114 log 不含秘密 | PASS | 每次的 log 都檢查 cookie、token 與金鑰欄位，0 筆。帶 query 的網址 0 筆 |

- 第 7 次的 nflease 印 `LEASE WARN`（沒有 `license released`），是預期結果。租約隨後 return，`holder: none`。19:44:45 前不排播放。
- 第 8 次（G7-AV）的同步與效能見 `docs/qa/G7-AV.md`。
- 原始碼項目（單元測試、clippy）：主 tree `1d35ffc` 的 `cargo test` 是 `260 passed; 0 failed; 1 ignored`。

## 原始資料

`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/` 的 `nfr.log`、`nfr2.log`、`nfr6.log`（本機，沒有 commit，key id 已遮蔽）。
