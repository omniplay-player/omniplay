# qa 報告：G7-NET3

- **Issue／PR：** issue #13（合併 commit `42890b1`，功能 commit `20306e0`）
- **版本：** main，`target/release/nfplay` 建置於 10:27（含 `20306e0`）
- **日期：** 2026-12-14
- **執行環境：** `tools/nflease.py run -- <主 tree>/tools/headless.sh ./target/release/nfplay play 81205851`。和 G7-NET2 共用同一次播放（lead 同意，決定 38）。
- **結論：** PASS。

## 結果

| qa 驗收 | 結果 | 證據 |
|---|---|---|
| 正常播放與按 q 結束都印 `license released`，沒有 E123 | PASS | 10:37:31 `license ok: 2 usable key(s)`，`playing title 81205851`。播放到 8.1 秒時用 mpv IPC 按 q。印 `license released`，結束碼 0。log 沒有 E123 |
| 錯誤路徑（以單元測試為準） | PASS | 主 tree `cargo test --release --locked`：`116 passed; 0 failed`。含 `first_update_failed_is_released_once`、`second_update_failed_is_released_once`、`second_license_without_key_is_released_once`、`prepare_failed_after_negotiate_is_released_once`、`failed_license_request_is_not_released` |

播完後執行 `tools/nflease.py return`，`holder: none`。詳細見 `docs/qa/G7-NET2.md`。

## v0.2.0-rc.2 重測

- **版本：** v0.2.0-rc.2（`e66788a`）
- **執行檔：** `~/.local/bin/nfplay-rc`（`/home/foxdie/.local/opt/nfplay/v0.2.0-rc.2/nfplay`）
- **日期：** 2026-12-14 18:10
- **執行環境：** 主 tree 的 `tools/headless.sh`，聲音送 `nfnull`。Netflix 項目在 `RC-v0.2.0` 租約內，經 `tools/nflease.py run --`，片名 81205851。
- **結論：** PASS。

| 項目 | 結果 | 證據 |
|---|---|---|
| 正常播放與 q 結束 | PASS | rc-1（18:10:30）：`license ok`，`playing title 81205851`，經 mpv IPC 按 q，`license released`，結束碼 0，沒有 E123 |

- 錯誤路徑以單元測試為準，是原始碼項目，和 main 報告相同。

原始資料：`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/rc022/`（本機，沒有 commit）。

## v0.2.0-rc.3 重測

- **版本：** v0.2.0-rc.3（`0eea37a`）
- **執行檔：** `~/.local/bin/nfplay-rc`（`/home/foxdie/.local/opt/nfplay/v0.2.0-rc.3/nfplay`）
- **執行環境：** 主 tree 的 `tools/headless.sh`，聲音送 `nfnull`。Netflix 項目在 `RC-v0.2.0` 租約內，經 `tools/nflease.py run --`，片名 81205851。
- **日期：** 2026-12-14 18:56
- **結論：** PASS。

| 項目 | 結果 | 證據 |
|---|---|---|
| 正常播放與 q 結束 | PASS | rc9（18:56:57）：`playing title 81205851`，播放 15 秒後經 mpv IPC 按 q，`license released`，結束碼 0，沒有 E123 |

- 同一張租約的 rc11 也釋放 1 次（`license released` 1 行）。
- 錯誤路徑以單元測試為準，是原始碼項目，和 main 報告相同。

原始資料：`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/nfr4.log`（本機，沒有 commit）。
