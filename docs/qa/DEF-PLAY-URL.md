# qa 報告：DEF-PLAY-URL

- **Issue／PR：** issue #159，PR #162（合併 commit `14b53bf`）
- **版本：** 改前 `444dd5f`（合併 commit 的第 1 個 parent），改後 `14b53bf`。2 個版本都用 `git archive` 取出，在 scratchpad 各自 build 與 `cargo test`，之後刪除 target。不是 rc。
- **日期：** 2026-12-15 13:43～14:17
- **執行環境：** 每次都用暫時的 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME`，經主 tree 的 `tools/headless.sh`。只執行程式會拒絕的網址，沒有播放，沒有對服務送請求。
- **結論：** PASS（backlog 驗收 (1)～(4)，issue #159 補充 1～4）。

## 結果

| 條件 | 結果 | 證據 |
|---|---|---|
| (1) `cargo test` 的案例 | PASS | 改後 `omniplay` 執行檔 `9 passed`（改前 5）。新增 `host_from_url_parsing`、`error_without_query_and_fragment`、`error_without_userinfo`、`scheme_only_at_start`，都 ok。`host_from_url_parsing` 含 `#`、`?`、`@`、`user:pw@`、`\`、`evilnetflix.com`、Disney+ 網域的同樣案例 |
| (2) 3 個網址不判定成 Netflix | PASS | 3 個都是結束碼 2，stderr 的錯誤 1 行，log 沒有 license 的行。錯誤行見下表 |
| (3) `https://www.NETFLIX.com/watch/123` | PASS | `host_from_url_parsing` 檢查它與 `HTTPS://Netflix.COM/title/123` 都得到 Netflix 與 id 123。qa 沒有用執行檔執行，因為會開始播 Netflix |
| (4) 既有的案例 | PASS | `netflix_targets`、`disney_targets`、`unknown_targets` 在改前與改後都 ok |
| 補充 4 測試數量 | PASS | lib `362 passed`（改前與改後相同），執行檔 5 → 9。clippy 依 platform 的結果：exit 0 |
| 回歸 | PASS | 改後 `--base <改前的結果>`：`summary pass=16 diff=0`。改前 `load_max=4.12`、改後 `load_max=4.26`，都是 `lowload=0`，依 lead 決定 79 採用 |

用改後的執行檔執行 `play <網址>` 的錯誤行（stderr 第 2 行，第 1 行是 `gpu drivers=...` 的 log）：

| 網址 | 結束碼 | 錯誤行的開頭 |
|---|---|---|
| `https://x#.netflix.com/watch/123` | 2 | `無法播放：不認得的網址或 id：https://x。` |
| `https://evil.com?.netflix.com/watch/1` | 2 | `無法播放：不認得的網址或 id：https://evil.com。` |
| `https://user@evil.com/watch/1` | 2 | `無法播放：不認得的網址或 id：https://evil.com/watch/1。` |
| `https://user:pw@www.netflix.com/watch/1` | 2 | `無法播放：不認得的網址或 id：https://www.netflix.com/watch/1。` |
| `https://evilnetflix.com/title/1` | 2 | `無法播放：不認得的網址或 id：https://evilnetflix.com/title/1。` |
| `https://example.com/x?token=secret#frag` | 2 | `無法播放：不認得的網址或 id：https://example.com/x。` |
| `abc` | 2 | `無法播放：不認得的網址或 id：abc。` |

- 7 個錯誤行都不含 `secret`、`frag`、`user`、`pw`。stdout 是空的。

## 說明

- 改前的執行檔會把部分網址判定成 Netflix 並開始播放，所以 qa 只用改後的執行檔執行這些網址。
- stderr 的第 1 行 `gpu drivers=radeon reason=boot-vga-0x1002 vulkan=true` 是 TD-PSS-VULKAN（`388bccd`）的 log，不是錯誤。

## 原始資料

- 記錄：scratchpad 的 `pu.log`、`pu/a*-new.err`、`pu/test-*.log`、`pu/regress-*.log`。
- 腳本：scratchpad 的 `pu.sh`。
