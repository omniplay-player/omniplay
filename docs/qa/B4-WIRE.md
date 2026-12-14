# qa 報告：B4-WIRE

- **Issue／PR：** issue #43，PR #48（合併 commit `909a19d`）

## v0.3.0-rc.1 重測

- **版本：** v0.3.0-rc.1（`fff5da5`）
- **執行檔：** `~/.local/bin/nfview-rc` 與 `~/.local/bin/nfplay-rc`（`/home/foxdie/.local/opt/nfplay/v0.3.0-rc.1/`）
- **執行環境：** `RC-v0.3.0` 租約內（22:49:07～23:45:47），經 `tools/nflease.py run --` 與主 tree 的 `tools/headless.sh`。
- **日期：** 2026-12-14 23:10:40～23:18:08（b4a、b4b，各 1 次 license）
- **結論：** PASS（REQ-BRW-051、052、023 與條件 4、6）。條件 7、8 是原始碼項目，rc build log 的 `cargo test` 是 lib 265 passed。

| 項目 | 結果 | 證據 |
|---|---|---|
| 1 REQ-BRW-051 回報 | PASS | b4a：`start position=0 ok`。跳轉 `engage position=600 ok`，暫停後 `engage position=609 ok`。結束 `engage position=699 ok`、`stop position=699 ok` |
| 3 REQ-BRW-052 回報失敗 | PASS | b4a（`NFVIEW_INJECT_NET_ERR=60:30:msl`）：`keepAlive position=645 failed`、`engage position=661 failed` 各 1 行。播放不中斷，之後 `engage position=696 ok` |
| 2 REQ-BRW-023 bookmark | PASS | b4b：`play start position id=81205851 start_s=699 (bookmark)`，和 b4a 最後的回報 699 相同。第 1 個畫面 `pts=699.032s` |
| 4 結束路徑 | PASS | b4a `q`、b4b `Esc` 都有 `license released`。b4b：`play end ... via=Esc license released report_ms=368 release_ms=194` |
| 5 第 2 次播放 | PASS | b4c 片尾後重播有新的 `start`，見 `docs/qa/B4-FIX.md` |
| 6 REQ-BRW-070 log | PASS | cookie、token 0 筆（`secret_hits=0`），帶 query 的網址 0 筆。`[events]` 行沒有 params |

- b4b：nfb 的 `home1.txt` 沒有 81205851。照計畫開「繼續觀看」第 1 部（影集 81205849），它的下一集是 81205851。

原始資料：`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/nf30/` 與 `/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/nf30.log`（本機，沒有 commit）。租約紀錄見 `handoff/RC-v0.3.0-qa.md`。
