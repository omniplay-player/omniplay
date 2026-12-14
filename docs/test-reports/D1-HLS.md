# 測試報告：D1-HLS

- **Issue／PR：** issue #136，PR #141（head `2366482`）
- **Review：** PASS（PR #141 留言）
- **合併 commit：** `072b4a4`（`tools/issue.py merge 141`，父 commit `0182a49`）
- **版號線：** v0.4.0
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-15

## 改動檔案（合併 commit 相對 main）

31 個檔，2130 行新增，49 行刪除。主要是：

- `src/hls.rs`、`src/hls/tests.rs`：HLS 主播放清單與各軌播放清單的解析、選軌、加密方式判定、字幕分段。
- `src/engine.rs`、`src/subs.rs`、`src/testcontent.rs`：HLS 來源接進 engine，Angel One HLS 測試內容。
- `src/bin/omniplay/commands/test_hls.rs`：新指令 `test-hls <cenc|cbcs> [秒數]`。
- `tests/fixtures/hls/`：播放清單與字幕的測試檔。

## 檢查程序

1. `nfperf.lock` 有量測在用。合併經 `tools/lowload.sh --max 99` 取得鎖後才執行（等待 203 s）。
2. 執行 `tools/issue.py merge 141`。
3. 實測用 `../wt/platform-merge` 的 `omniplay`。它和 `072b4a4` 的程式相同。
4. regress 與 `test-hls` 經 `tools/lowload.sh --max 4` 執行。每次用新的暫時 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME`（lead 決定 77）。
5. regress 的 base 是 TD-MULTISRC 合併後（`28d2f09`）的結果檔。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 309 passed，1 ignored，0 failed（合併前 289） |
| clippy | `cargo clippy --release --locked --all-targets -- -D warnings`（platform-merge） | exit 0 |
| 合併與 push | `tools/issue.py merge 141` | `MERGED PR #141 (D1-HLS) as 072b4a4; pushed main` |
| 驗收補充 3（regress） | `tools/regress.sh --base <28d2f09 的結果>` | `summary pass=16 diff=0`，exit 0。`play.frames=720`、`dropped_pct=0.00`、`p95_err_ms=0.5`、`audio.samples=938`、`index.fragments=222` |
| 一行試播 | `tools/headless.sh omniplay test-hls cenc 60` | exit 0。`encryption cenc`，音軌 5 條（en fr de it es），字幕 4 條。`frames: shown=1500 dropped=0 (0.00%)`，同步 `p95|err|=0.3ms`，`cdm: nonmono=0 decode_errors=0` |
| lowload | 同上 | `load_max=1.33`，`lowload=1` |
| CDM 目錄 | 跑完後看暫時目錄 | 沒有任何 cdm 檔案 |

## 沒有驗證的項目

- REQ-DSN-020～025 其他條件（`cbcs`、跳轉、切換音軌、字幕、拒絕的加密方式）：以 PR #141 內文為準。
- 驗收補充 2（log 不含 token）：本次只用公開測試內容，沒有 token。以 PR 內文為準。

## 注意

- 刪除 swe-82 的 worktree 時，有 1 組無頭 KWin（`kwin_wayland --socket nftest`，已執行約 95 分鐘）的工作目錄在這個 worktree 裡。它是之前的 `headless.sh` 留下的。工作目錄刪除不影響它執行。

## 交給 qa

- 照 REQ-DSN-020～025 與 issue #136 的驗收補充。
