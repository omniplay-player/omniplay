# qa 報告：G7-NET2

- **Issue／PR：** issue #9，PR #11（合併 commit `4a7a700`）
- **版本：** main，`target/release/nfplay` 建置於 10:27（含 G7-NET2 與 G7-NET3 `20306e0`）
- **日期：** 2026-12-14
- **執行環境：** `tools/nflease.py run -- <主 tree>/tools/headless.sh ./target/release/nfplay play 81205851`。租約由 lead 發放（G7-NET2）。
- **結論：** PASS（qa 驗收 2 項都通過）。

## 結果

| qa 驗收 | 結果 | 證據 |
|---|---|---|
| `site ok` 之前按 Ctrl-C：印 `interrupted before license`，結束碼 130，沒有 license 請求 | PASS | 10:32:12～10:32:16。SIGINT 送給 nfplay 程序本身（不送給 `nflease.py`）。輸出只有 2 行：`[nfplay] stopping before license; press Ctrl-C again to quit now`、`interrupted before license`。結束碼 130。沒有 `site ok`、`license ok` |
| 正常播放與按 q 結束：`license released` | PASS | 10:37:31 `license ok: 2 usable key(s)`，接著 `playing title 81205851`。播放到 8.1 秒時用 mpv IPC 按 q。印 `license released`，結束碼 0（10:37:42） |
| 單元測試（主 tree `cargo test --release --locked`） | PASS | `116 passed; 0 failed`。含 `interrupted_before_handshake_or_license`、`ctrl_c_text_with_and_without_license`、`first_license_without_key_is_released_before_retry`、`failed_license_request_is_not_released`、`pick_streams_regression` |

- 2 次執行都沒有 E123，也沒有 `retrying with title PSSH`、`license with pre-init session failed`。
- 播完後執行 `tools/nflease.py return`，`holder: none`。

## 執行順序說明

lead 第 1 次核准後，qa 啟動 6 次的腳本。第 1 次（`site ok` 前 Ctrl-C）跑完後，收到「僅 1 次」的指示，qa 立即停止腳本，其他 4 次沒有執行。第 1 次沒有送出 license 請求。

## 原始資料

`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/nf2/` 與 `nf1/`（本機，沒有 commit，key id 已遮蔽）。

## v0.2.0-rc.2 重測

- **版本：** v0.2.0-rc.2（`e66788a`）
- **執行檔：** `~/.local/bin/nfplay-rc`（`/home/foxdie/.local/opt/nfplay/v0.2.0-rc.2/nfplay`）
- **日期：** 2026-12-14 18:05～18:11
- **執行環境：** 主 tree 的 `tools/headless.sh`，聲音送 `nfnull`。Netflix 項目在 `RC-v0.2.0` 租約內，經 `tools/nflease.py run --`，片名 81205851。
- **結論：** 第 2 項 PASS。第 1 項（`site ok` 之前按 Ctrl-C）沒有重測。

| 項目 | 結果 | 證據 |
|---|---|---|
| `site ok` 之前按 Ctrl-C | 沒有重測 | 要另外 1 次 run（0 次 license）。沒有排在這次租約內 |
| 正常播放與按 q 結束 | PASS | rc-1（18:10:30）：`license ok`，經 mpv IPC 按 q，`license released`，結束碼 0 |

原始資料：`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/rc022/`（本機，沒有 commit）。

## v0.2.0-rc.3 重測

- **版本：** v0.2.0-rc.3（`0eea37a`）。第 2 項沿用 v0.2.0-rc.2 的結果，rc.3 的差異只有 nfplay。第 1 項在 rc.3 重測
- **執行檔：** `~/.local/bin/nfplay-rc`（`/home/foxdie/.local/opt/nfplay/v0.2.0-rc.3/nfplay`）
- **執行環境：** 主 tree 的 `tools/headless.sh`，聲音送 `nfnull`。Netflix 項目在 `RC-v0.2.0` 租約內，經 `tools/nflease.py run --`，片名 81205851。
- **日期：** 2026-12-14 18:46
- **結論：** PASS（第 1、2 項）。

| 項目 | 結果 | 證據 |
|---|---|---|
| `site ok` 之前按 Ctrl-C | PASS | n2（18:46:35.343 開始）：18:46:35.737 送 SIGINT 給 pid 3948（nfplay 本身）。輸出只有 `[nfplay] stopping before license; press Ctrl-C again to quit now` 與 `interrupted before license`。結束碼 130。沒有 `site ok`、`license ok`，license 0 次 |
| 正常播放與按 q 結束 | PASS（沿用） | rc.2 rc-1（18:10:30）。rc.3 的 rc9（18:56:57）也是 `license released`，結束碼 0 |

原始資料：`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/nfr4.log`（本機，沒有 commit）。
