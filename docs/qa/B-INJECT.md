# qa 報告：B-INJECT

- **Issue：** issue #25（合併 `13cea70`）
- **版本：** main `e4dfafc`
- **日期：** 2026-12-14
- **執行環境：** 主 tree。不送請求到 Netflix。圖片由本機 `python3 -m http.server`（127.0.0.1）提供。
- **結論：** PASS（驗收 Steps 6～8）。有 1 項觀察，見下方。

## 結果

| 項目 | 結果 | 證據 |
|---|---|---|
| 6 單元測試 | PASS | `catalog::tests::inject_check_window`、`catalog::tests::inject_child`、`netinject::tests::window_and_scope` 都 ok |
| 7 `catalog` 注入、http 網址 | PASS | `NFVIEW_INJECT_NET_ERR=0:30:catalog`：`injected network error (catalog), retry in 1000 ms`，之後 `failed key=2_665x375 ... injected network error (catalog)`，`result ready=0 failed=1`。log 的 `token=` 0 行 |
| 7 `media` 注入 | PASS | `NFVIEW_INJECT_NET_ERR=0:30:media`：本機檔與 http 網址都 `ready=1 failed=0` |
| 8 `cargo test`、clippy | PASS | `230 passed; 0 failed; 1 ignored`。clippy 警告不含 `catalog.rs`、`commands/catalog.rs`、`commands/test_poster.rs` |

## 觀察

- issue 的一行試播用本機檔（`tests/fixtures/poster.jpg`）。`catalog` 注入時，本機檔照樣 `ready=1`，沒有 `Failed`。本機檔不經網路，不受網路注入影響。用 http 網址時才判定 `Failed`。
- `browse --fake` 加 `NFVIEW_INJECT_NET_ERR=0:30:catalog`：首頁照常載入（`page=home ready ms=514`）。假資料不經網路，不受注入影響。REQ-BRW-004 的錯誤畫面用 `--fake-fail` 驗收（`docs/qa/B3.md` 條件 6）。

## 原始資料

`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/bset.log` 與同目錄的 `bset/`（本機，沒有 commit）。

## v0.3.0-rc.1 重測

- **版本：** v0.3.0-rc.1（`fff5da5`）
- **執行檔：** `~/.local/bin/nfview-rc` 與 `~/.local/bin/nfplay-rc`（`/home/foxdie/.local/opt/nfplay/v0.3.0-rc.1/`）
- **執行環境：** 主 tree 的 `tools/headless.sh`，聲音送 `nfnull`。只用公開測試內容與假資料。
- **日期：** 2026-12-14 22:49～22:50
- **結論：** PASS（Steps 7）。Steps 6、8 是原始碼項目，rc build log 的 `cargo test` 是 lib 265 passed。

| 項目 | 結果 | 證據 |
|---|---|---|
| 7 `catalog` 注入、本機檔 | PASS | `ready=1 failed=0` |
| 7 `catalog` 注入、http 網址 | PASS | `injected network error (catalog), retry in 1000 ms`，之後 `failed`。`ready=0 failed=1` |
| 7 `media` 注入 | PASS | 本機檔與 http 網址都 `ready=1 failed=0`，海報不受影響 |
| 7 瀏覽畫面注入 | PASS | `browse --fake` 加 `catalog` 注入：結束碼 0，沒有 panic，`token=` 0 行 |

原始資料：`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/rc030/`（本機，沒有 commit）。腳本是上一層的 `rc030.sh` 與 `r30-*.sh`。
