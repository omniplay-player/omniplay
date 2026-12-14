# qa 報告：B4-FIX

- **Issue／PR：** issue #53，PR #58（合併 commit `37412eb`）

## v0.3.0-rc.1 重測

- **版本：** v0.3.0-rc.1（`fff5da5`）
- **執行檔：** `~/.local/bin/nfview-rc` 與 `~/.local/bin/nfplay-rc`（`/home/foxdie/.local/opt/nfplay/v0.3.0-rc.1/`）
- **執行環境：** `RC-v0.3.0` 租約內（22:49:07～23:45:47），經 `tools/nflease.py run --` 與主 tree 的 `tools/headless.sh`。 假資料項目用主 tree 的 `tools/headless.sh`。
- **日期：** 2026-12-14 23:17～23:24（b4b、b4c）
- **結論：** PASS（條件 1、2、5）。條件 3、4 是原始碼項目，rc build log 的 `cargo test` 是 lib 265 passed。

| 項目 | 結果 | 證據 |
|---|---|---|
| 1 bookmark 起點 | PASS | b4b：bookmark 699 s 沒有超過門檻，`start_s=699 (bookmark)`。第 1 個畫面 `pts=699.032s`，誤差 < 1 s |
| 2 片尾後重播 | PASS | b4c：`seek=4415`，`end of stream at 4431.296s`，`stop position=4431 ok`。按播放鍵後 `replay from 0: new session at the next tick`，新的 `start position=0 ok` |
| 2 重播後的回報 | PASS | 暫停 `engage position=7 ok`，跳轉 `engage position=300 ok`，結束 `engage position=306 ok`、`stop position=306 ok`。`stop` 共 2 行，沒有重複 |
| 5 license 次數 | PASS | b4c：`license ok` 1 次，`license released` 1 次。重播沒有重新取 license |

原始資料：`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/nf30/` 與 `/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/nf30.log`（本機，沒有 commit）。租約紀錄見 `handoff/RC-v0.3.0-qa.md`。
