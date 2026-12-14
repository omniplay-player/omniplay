# 測試報告：DEF-RC2-SIGINT

- **Issue／PR：** issue #86，PR #88（head `8cb9ae0`）
- **Review：** PASS（PR #88 留言）
- **合併 commit：** `d064877`（`tools/issue.py merge 88`，父 commit `bc9b8da`）
- **版號線：** v0.2.0（擋 promote）。已 pick 到 `release/v0.2.0`（`0eea37a`），出 `v0.2.0-rc.3`
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-14

## 改動檔案（合併 commit 相對 main）

```
 src/bin/nfplay.rs |  2 ++
 src/player.rs     | 67 ++++++++++++++++++++++++++++++++++++++++++++++++++++---
 tools/sigrepro.py | 62 ++++++++++++++++++++++++++++++++++++++++++++++++++
 3 files changed, 128 insertions(+), 3 deletions(-)
```

`mpv_initialize` 之後，nfplay 把 SIGINT、SIGTERM、SIGHUP 的 handler 從 mpv 收回。`test-play` 和 `netflix::play` 一樣先裝 handler。

## 檢查程序

1. 確認主 tree 暫存區是空的，而且沒有進行中的合併。
2. 執行 `tools/issue.py merge 88`。
3. 執行 `tools/release.py pick 0.2.0 d064877`。
4. 執行 `tools/release.py rc 0.2.0`。
5. 在主 tree 重新 build，跑 `player` 單元測試、clippy、`tools/sigrepro.py`。

## 第 3 步：pick 的方式

lead 寫的是 pick 992e1ba 與 8cb9ae0。實際上 pick 的是合併 commit `d064877`（`cherry-pick -x -m 1`）。原因：

- `git diff d064877^1 d064877` 和 `git diff 992e1ba^ 8cb9ae0` 完全相同（`diff -q` 沒有差異）。分支上只有這 2 個 commit。
- `release.py` 用 first-parent 的 `Merge branch '<TaskID>'` 找任務。pick 合併 commit，rc 報告與 `promote --check` 才會列出 DEF-RC2-SIGINT。DEF-SEEK-FROM 用相同的方式。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 264 passed，1 ignored，另 1 passed，0 failed |
| 合併與 push | `tools/issue.py merge 88` | `MERGED PR #88 (DEF-RC2-SIGINT) as d064877; pushed main` |
| pick | `tools/release.py pick 0.2.0 d064877` | `picked d064877 -> 0eea37a`，沒有衝突 |
| rc | `tools/release.py rc 0.2.0` | `RELEASE RC v0.2.0-rc.3 @ 0eea37aec`。release 線 lib 140 passed，1 ignored |
| rc 安裝 | `ls -l ~/.local/bin/nfplay-rc ~/.local/bin/nfview-rc` | 都指向 `~/.local/opt/nfplay/v0.2.0-rc.3/` |
| 單元測試 | `cargo test --release --locked --lib player` | 4 passed，含 `ctrl_c_handler_survives_mpv_initialize` |
| clippy | `cargo clippy --release --all-targets` | 只有 `src/engine.rs:2853`，和合併前相同 |
| SIGINT 實測 | `python3 -I tools/sigrepro.py <nfplay> -` 與 `<nfplay> 300` | 見下表 |
| core dump | `coredumpctl list --since -10min` | 沒有項目 |

`tools/sigrepro.py` 的結果（Sintel `test-play vo=null ao=null`，獨立 session，經主 tree 的 `headless.sh`）：

| nfplay | 只送 1 次 | 間隔 300 ms 送第 2 次 |
|---|---|---|
| v0.2.0-rc.2 | `SIGINT caught until exit: True`，returncode 0 | `caught before 2nd: True`，returncode 0 |
| v0.2.0-rc.3 | `SIGINT caught until exit: True`，returncode 0 | `caught before 2nd: True`，returncode 0 |
| main（`d064877` 之後） | `SIGINT caught until exit: True`，returncode 0 | `caught before 2nd: True`，returncode 0 |

- 在這台機器上，`test-play` 用 rc.2 也沒有重現 -2。所以 `sigrepro.py` 的實測無法區分修正前後。修正的證據是單元測試 `ctrl_c_handler_survives_mpv_initialize`（PR 內文的反向檢查：拿掉 `reclaim_signals()` 時這個測試失敗）。
- Netflix 的實測（rc-2）由 qa 在租約內用 rc.3 做。

## 交給 qa

- rc.3：tag `v0.2.0-rc.3`，commit `0eea37a`。`~/.local/bin/nfplay-rc`、`nfview-rc` 已指向 rc.3。
- lead 發租約後播：G7-NET 第 2 項、G7-NET2 第 1 項、rc-2（本 issue 驗收條件 3）。
- 注意：`promote --check` 對 rc.3 檢查每個任務的 `**版本：** v0.2.0-rc.3`。rc.2 的結果要沿用時，qa 報告的版本行要寫 rc.3。
