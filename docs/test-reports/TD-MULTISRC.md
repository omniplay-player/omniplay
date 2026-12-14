# 測試報告：TD-MULTISRC

- **Issue／PR：** issue #122，PR #125（head `9214c66`）
- **Review：** 第 2 輪 PASS（PR #125 留言），regress 條件由 lead 確認（issue #122）
- **合併 commit：** `28d2f09`（`tools/issue.py merge 125`，父 commit `c99dbd2`）
- **版號線：** v0.4.0
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-15

## 改動檔案（合併 commit 相對 main）

```
 src/bin/omniplay/commands/browse.rs |  22 +-
 src/bin/omniplay/commands/play.rs   |  19 +-
 src/browse.rs                       | 514 ++++++++++++++++++++----------------
 src/catalog.rs                      |  37 +++
 src/lib.rs                          |   1 +
 src/service.rs                      | 117 ++++++++
 src/ui.rs                           |   3 +-
 7 files changed, 463 insertions(+), 250 deletions(-)
```

多服務的前置資料結構（`src/service.rs`）。不改畫面、log 字串與行為。

## 檢查程序

1. `nfperf.lock` 有量測在用。合併經 `tools/lowload.sh --max 99` 取得鎖後才執行（等待 254 s）。
2. 執行 `tools/issue.py merge 125`。main 已有 DEF-PLAY-BACK（`179df31`），2 個 PR 都改 `src/ui.rs`、`src/browse.rs`，合併沒有衝突。
3. 實測用 `../wt/platform-merge` 的 `omniplay`。它和 `28d2f09` 的差異只有 `tasks/backlog.md`。
4. regress 與 `browse --fake` 經 `tools/lowload.sh --max 4` 執行。每次用新的暫時 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME`（lead 決定 77）。
5. base 用 swe-75 的 `origin/main` `1b2998c` build 與它的 regress 結果檔 `regress-base5.txt`。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 289 passed，1 ignored，0 failed（合併前 284） |
| clippy | `cargo clippy --release --locked --all-targets -- -D warnings`（platform-merge） | exit 0 |
| 合併與 push | `tools/issue.py merge 125` | `MERGED PR #125 (TD-MULTISRC) as 28d2f09; pushed main` |
| 驗收條件 2 | `tools/regress.sh --bin <合併後> --base regress-base5.txt` | `summary pass=16 diff=0`，exit 0。`play.frames=720`、`dropped_pct=0.00`、`p95_err_ms=0.6`、`audio.samples=938`、`index.fragments=222` |
| 驗收條件 3 | `browse --fake tests/fixtures/browse`，swe-75 的腳本（首頁、詳細頁、換季、播放、`q`、`Esc`、電影播放、搜尋 `river`、返回、結束），base 與合併後各 1 次 | 2 次都 exit 0。去掉時間與毫秒數字後都是 107 行。唯一的差異是第 2 行的暫時快取路徑（2 次用不同的暫時目錄） |
| license | 同上 | 2 次播放都是 `play end ... via=Q license released`，base 與合併後相同 |
| lowload | 同上 | `load_max=1.79`，`lowload=1` |
| CDM 目錄 | 跑完後看暫時目錄 | 沒有任何 cdm 檔案 |

## 沒有驗證的項目

- 驗收條件 5（不改 log 字串與畫面）：只用上面的 log 比對。截圖以 PR 內文為準。

## 交給 qa

- 照 issue #122 的驗收條件。本任務沒有使用者可見的改變。
