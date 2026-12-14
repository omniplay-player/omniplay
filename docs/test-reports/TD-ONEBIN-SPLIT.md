# 測試報告：TD-ONEBIN-SPLIT

- **Issue／PR：** issue #128，PR #129（head `46e1406`）
- **Review：** PASS（PR #129 留言）
- **合併 commit：** `6069e00`（`tools/issue.py merge 129`，父 commit `17a9168`）
- **版號線：** v0.4.0
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-15

## 改動檔案（合併 commit 相對 main）

```
 docs/usage.md                   |  31 +-
 src/bin/{nfplay.rs => nfpoc.rs} |  42 +--
 src/catalog.rs                  |   2 +-
 src/lib.rs                      |   1 -
 src/msl.rs                      |   2 +-
 src/netflix.rs                  | 222 ++------------
 src/player.rs                   | 654 ----------------------------------------
 7 files changed, 63 insertions(+), 891 deletions(-)
```

`nfplay` 改名成 `nfpoc`，只留 4 個 POC 指令。mpv 播放路徑（`src/player.rs`）與 `login`、`play`、`test-play` 已刪除。

## 檢查程序

1. 確認主 tree 暫存區是空的，而且沒有進行中的合併。
2. 執行 `tools/issue.py merge 129`。
3. `nfperf.lock` 當時有量測在用，所以沒有重新 build 主 tree。執行檔用 `../wt/platform-merge` 剛 build 的。它和 `6069e00` 的差異只有文件（`docs/multiservice/roadmap.md`、`docs/requirements/multi-service.md`、`handoff/KICKOFF-lead.md`、`tasks/backlog.md`）。
4. 對照組用 v0.3.0 安裝目錄的 `nfplay`（`~/.local/opt/nfplay/v0.3.0-rc.1/nfplay`）。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 273 passed，1 ignored，0 failed（合併前 279，刪掉的測試名稱見 PR #129） |
| clippy | `cargo clippy --release --locked --all-targets -- -D warnings`（platform-merge） | exit 0 |
| 合併與 push | `tools/issue.py merge 129` | `MERGED PR #129 (TD-ONEBIN-SPLIT) as 6069e00; pushed main` |
| 驗收條件 1 | `ls src/bin/nfplay.rs` | 不存在 |
| 驗收條件 1 | `nfpoc`（不帶參數） | `usage: nfpoc test-license \| test-decrypt <file> \| probe <title-id\|watch-url> \| bench [cdm\|ffmpeg\|ffmpeg1] [frames]`。沒有 `login` 與播放指令 |
| 驗收條件 2 | `rg -n 'link\(name = "mpv"\)' src` | 0 筆 |
| 驗收條件 2 | `ldd nfview nfpoc \| rg -c mpv` | 0 筆 |
| 驗收條件 3 | `rg -n 'nfplay login' src docs/usage.md` | 0 筆 |
| 驗收條件 5 | `test-license`，v0.3.0 `nfplay` 與 `nfpoc` | 兩邊相同：`challenge: 1714 bytes`、`license: 1228 bytes`、5 個 key id 都是 `status usable` |
| 驗收條件 5 | `test-decrypt <angel-one 檔>` | 兩邊相同：`Error: truncated box`。platform 找到的檔只有 65536 bytes（不完整），無法驗證解密樣本數。完整檔的結果（ok 1300 fail 0）以 PR #129 內文為準 |
| 驗收條件 5 | `nfpoc probe`、`nfpoc test-decrypt`（不帶參數） | 都印用法，exit 1 |

## 沒有驗證的項目

- 驗收條件 4 的 regress：`nfperf.lock` 有量測在用，沒有跑。以 PR #129 內文為準。
- `probe` 與 `bench`：需要 Netflix，不執行。

## 會失效的工具（交給 TD-ONEBIN-TOOLS）

`nfplay` 執行檔已不存在。下面的工具仍寫 `nfplay`：

- `tools/release.py`：`BINS = ("nfplay", "nfview")`。從 main 出 rc（0.4.0）時，安裝與打包會找不到 `nfplay`。從 `v0.3.0` 開的 hotfix 線仍有 `nfplay`，不受影響。
- `tools/nflease.py`、`tools/play.sh`、`tools/chrome_netflix.py`：Netflix 播放走 `nfplay`。main 上的 Netflix 實測要改用 `nfview`。
- `tools/sigrepro.py`：DEF-RC2-SIGINT 的重現工具，用 `nfplay test-play`。

## 交給 qa

- 驗收條件 1～3 與 5 的 `test-license` 可以直接重跑。`test-decrypt` 需要完整的公開測試檔。
- main 上已沒有 `nfplay`。Netflix 實測照 `nfview` 的流程。
