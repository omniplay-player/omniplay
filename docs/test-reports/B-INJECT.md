# 測試報告：B-INJECT

- **Issue／PR：** issue #25，PR #27（head `e478516`）
- **Review：** PASS（PR #27 留言）
- **合併 commit：** `13cea70`（`tools/issue.py merge 27`，父 commit `79e5f7b`）
- **版號線：** v0.3.0
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-14

## 改動檔案（合併 commit 相對 main）

```
 src/bin/nfview/commands/catalog.rs     |  2 ++
 src/bin/nfview/commands/test_poster.rs |  2 ++
 src/catalog.rs                         | 57 ++++++++++++++++++++++++++++++++--
 3 files changed, 58 insertions(+), 3 deletions(-)
```

沒有新增相依套件。

## 檢查程序

1. 確認主 tree 暫存區是空的，而且沒有進行中的合併。
2. 執行 `tools/issue.py merge 27`。
3. 在主 tree 重新 build。用本機 HTTP 伺服器（127.0.0.1:18765）提供 `tests/fixtures/poster.jpg`，依序跑 `catalog`、`media`、不注入 3 種情況。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 178 passed，1 ignored，另 1 passed，0 failed（合併前 lib 176 個） |
| 合併與 push | `tools/issue.py merge 27` | `MERGED PR #27 (B-INJECT) as 13cea70; pushed main` |
| 注入 `catalog` | `NFVIEW_INJECT_NET_ERR=0:30:catalog ./target/release/nfview test-poster --allow-http 1:665x375=http://127.0.0.1:18765/poster.jpg` | exit 0。`failed=1`，沒有請求到伺服器 |
| 注入 `media` | 同上，`0:30:media` | exit 0。`ready=1`（`catalog` 範圍以外不受影響） |
| 不注入 | 同上，不設環境變數 | exit 0。`ready=1` |

```
===== catalog
[poster] http://127.0.0.1:18765/poster.jpg injected network error (catalog), retry in 1000 ms
[poster] failed key=1_665x375 url=http://127.0.0.1:18765/poster.jpg injected network error (catalog)
1_665x375 failed
result ready=0 failed=1 ms=1019 | mem bytes=0 items=0 disk bytes=0 files=0
===== media
[netinject] network errors from 0.0 s for 30.0 s, scope media
[poster] fetch key=1_665x375 bytes=4888 ms=24
result ready=1 failed=0 ms=44 | mem bytes=997500 items=1 disk bytes=4888 files=1
===== none
[poster] fetch key=1_665x375 bytes=4888 ms=15
result ready=1 failed=0 ms=30 | mem bytes=997500 items=1 disk bytes=4888 files=1
```

http.log 有 3 次 GET：1 次是 platform 確認伺服器已啟動，另外 2 次來自 `media` 與不注入。`catalog` 那次沒有請求。

### 注意：issue 的一行試播

issue #25 的一行試播用本機檔案（`1:665x375=tests/fixtures/poster.jpg`）。本機檔案不走 HTTP，所以注入不生效，結果是 `ready=1`。這是預期行為。

請改用 PR #27 內文的修正版：本機 HTTP 伺服器，加 `--allow-http`。

## 交給 qa

- REQ-BRW-004 用 `NFVIEW_INJECT_NET_ERR=…:catalog` 驗收。和 B3 的錯誤畫面一起驗。
