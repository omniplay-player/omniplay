# qa 報告：DEF-SEARCH

- **Issue：** issue #81（合併 `4cfaa09`）
- **日期：** 2026-12-14
- **結論：** PASS（triage 方案第 4 節第 2、3、4 條）。

## 季數（第 3 條，15:54，租約 G7-PLAY，0 次 license）

- 主 tree main `e4261ef`：`catalog details 80057281` 是 `seasons 5 | episodes 42`。`catalog seasons 80057281` 是 `5 seasons`，每季集數 8、9、8、9、8。
- 季數 5 ≥ 4，2 個指令的季數相同。

## 搜尋（第 2、4 條）

- 時間：17:00:36～17:01:06。租約 DEF-SEARCH，1 次 run，0 次 license。做完已 return。
- 執行檔：主 tree `./target/release/nfview`，16:39:38 build（含 `4cfaa09`）。

| 字詞 | 結束碼 | `[catalog] search` | 結果 | 第 1 頁 |
|---|---|---|---|---|
| `紙房子` | 0 | 1393 ms | 47 筆 | 前 4 筆的片名都含「紙房子」 |
| `stranger` | 0 | 1432 ms | 47 筆 | 第 2 筆是「怪奇物語」（80057281），第 4 筆是「怪奇物語：1985 故事集」 |
| `zzqqxx123` | 0 | 596 ms | `no results` | — |

- 3 次都沒有 `GraphQL error`。搜尋耗時都 < 3 秒（REQ-BRW-030）。指令的整體時間 3.8～4.8 s，其中約 3 s 是讀取網站設定（`site`），不屬於搜尋。
- 瀏覽頁的中文搜尋（`紙房子`）：`search send term_len=3`，`page=search ready ms=1190 count=47`。程式內截圖顯示 4 欄海報與片名。
- 第 4 條：輸出與 log 中 `authURL` 0 次。cookie 與 token 0 筆，帶 query 的網址 0 筆。
- 觀察：搜尋結果的海報是服務提供的圖片，部分圖片本身有紅色的「TOP 10」與「最新上線」標籤。這是圖片內容，不是播放器的介面。是否違反 REQ-BRW-072，請 pm 判定。

## v0.3.0-rc.1 重測

- **版本：** v0.3.0-rc.1（`fff5da5`）
- **執行檔：** `~/.local/bin/nfview-rc` 與 `~/.local/bin/nfplay-rc`（`/home/foxdie/.local/opt/nfplay/v0.3.0-rc.1/`）
- **執行環境：** `RC-v0.3.0` 租約內（22:49:07～23:45:47），經 `tools/nflease.py run --` 與主 tree 的 `tools/headless.sh`。
- **日期：** 2026-12-14 22:51～22:52（nfb，0 次 license）
- **結論：** PASS（第 2、3、4 條）。

| 項目 | 結果 | 證據 |
|---|---|---|
| 2 搜尋有結果 | PASS | `紙房子`、`stranger` 與其他 5 個字詞各 47 筆，結果各不相同。`zzqqxx123`：`no results`，結束碼 0 |
| 2 搜尋時間 | PASS | 608～1333 ms（< 3 s） |
| 3 季數 | 記錄 | `seasons` 8 部都是 1 季，結束碼 0。和 main 的結果相同 |
| 4 瀏覽頁搜尋 | PASS | 中文 2 字：`search send term_len=2`，`page=search ready ms=1141 count=47` |
| 不洩漏 | PASS | `authURL` 的值 0 筆（`secret_hits=0`） |

原始資料：`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/nf30/` 與 `/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/nf30.log`（本機，沒有 commit）。租約紀錄見 `handoff/RC-v0.3.0-qa.md`。
