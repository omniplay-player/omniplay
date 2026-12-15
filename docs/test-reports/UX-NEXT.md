# 測試報告：UX-NEXT

- **Issue／PR：** issue #158，PR #160（head `309214b`）
- **Review：** 第 2 輪 PASS（PR #160 留言）
- **合併 commit：** `c029c92`（`tools/issue.py merge 160`）
- **版號線：** v0.4.0
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-15

## 改動檔案（合併 commit 相對 main）

```
 docs/usage.md                             |  52 +++
 src/bin/omniplay/commands/play.rs         |   4 +-
 src/bin/omniplay/commands/test_hls.rs     |   1 +
 src/bin/omniplay/commands/test_play.rs    |   1 +
 src/browse.rs                             | 240 +++++++++++-
 src/player_bar.rs                         |   1 +
 src/player_next.rs                        | 588 ++++++++++++++++++++++++++++++
 src/ui.rs                                 |  13 +-
 tests/fixtures/browse/titles-ux-next.json |   3 +
 9 files changed, 886 insertions(+), 17 deletions(-)
```

播完自動播下一集（倒數）、「選集」按鈕、無人操作時停止連播。

## 檢查程序

1. D1-CATALOG（PR #147）和 main 一起 build 失敗，已退回 lead。UX-NEXT 先合併。
2. 合併前，把 UX-BAR 合併後（`35843f9`）的 `omniplay` 當作 base。
3. 合併經 `tools/lowload.sh --max 99` 取得 `nfperf.lock` 後執行（等待 257 s），再執行 `tools/issue.py merge 160`。
4. 合併後，把 platform-merge 的 `omniplay`（`9caf7c5`，程式和 `c029c92` 相同）複製出來實測。
5. 全部經 `tools/lowload.sh --max 4` 執行。每次用新的暫時 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME`。只用 `--fake` 與 Sintel。
6. 比對 log 前，去掉時間欄位（`t`、`epoch`、`latency`、`pos`、各種 `ms`）與暫時路徑。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 374 passed，2 ignored，0 failed（合併前 366） |
| clippy | `cargo clippy --release --locked --all-targets -- -D warnings`（platform-merge） | exit 0 |
| 合併與 push | `tools/issue.py merge 160` | `MERGED PR #160 (UX-NEXT) as c029c92; pushed main` |
| 文件寫法 | `node ~/.claude/skills/sttc/scripts/sttc_lint.mjs docs/usage.md` | `0 finding(s)` |
| 條件 4：`browse --fake` | 首頁、詳細頁、播第 1 集、`A` 開面板、下移、Enter（選 nl）、`Esc`、`Esc`、`Q`。base 與新版同一個腳本 | 2 個都 exit 0。`[ui]`、`[browse]` 行 59 對 61。多 2 行：`[browse] license request id=95034000`、`[ui] next: input seen (unattended count 0 -> 0)`。其他相同 |
| 條件 4：regress | `tools/regress.sh --base <35843f9 的結果>` | `summary pass=16 diff=0`，exit 0 |

- 實測與 regress 的 `load_max=6.03`，`lowload=0`。原因是本機有 3 個不屬於本專案的 `qemu-system-x86` 持續使用 CPU。這些項目只看結束碼與 log，regress 的同步誤差在門檻內，所以採用。
- `next: input seen (unattended count 0 -> 0)` 是 review 的 nit（計數已經是 0 時仍印 log），lead 決定不處理。

## 沒有驗證的項目

- 條件 1～3：要播到片尾，以 PR 內文與 review 為準。項目如下：
  - 換集時 `license released` 早於下一集的 license 請求，每集 release 1 次。
  - 電影與最後一集沒有下一集按鈕。
  - 截圖。

## 交給 qa

- 照 issue #158 的驗收條件（REQ-UX-023、031、032、033、050、051）。
