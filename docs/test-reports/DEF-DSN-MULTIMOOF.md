# 測試報告：DEF-DSN-MULTIMOOF

- **Issue／PR：** issue #228，PR #235（head `9594505`）
- **Review：** PASS（issue #228 lead 留言）
- **合併 commit：** `62ad90a`（`tools/issue.py merge 235`）
- **版號線：** v0.4.0
- **日期：** 2026-12-16

## 改動檔案（PR）

```
 src/engine.rs | 506 +++++++++++++++++++++++++++++++++++++++++++++++++++++------
 1 file changed, 453 insertions(+), 53 deletions(-)
```

HLS 的 1 個分段檔有多組 `moof` 加 `mdat` 時，每一組都送去解碼。之前只處理第 1 組。每個 HLS 分段下載完成時，log 多 1 行 `[engine] hls <video|audio> segment N: moofs=K`。

## 檢查程序

1. 合併前確認 PR head 是 `9594505`。
2. 合併經 `tools/lowload.sh --max 99 --hold 1` 取得 `nfperf.lock` 後執行（等待 1 s），再執行 `tools/issue.py merge 235`。
3. 實測用 platform-merge 的執行檔與 lib 測試執行檔（`a2ba547`，`src` 和 `62ad90a` 相同）。
4. 每個指令都加 `tools/lowload.sh --max 99 --hold 1` 與主 tree 的 `tools/headless.sh`。用暫時的 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME`。只用公開測試內容，沒有送 Disney+ 或 Netflix 的請求。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 564 passed，4 ignored，0 failed（合併前 559 passed，3 ignored）。`omniplay` 執行檔 19 passed（和合併前相同） |
| 新增的單元測試 | 同上 | `multimoof_audio_two_groups`、`multimoof_in_small_chunks`、`multimoof_job_sends_every_group`、`multimoof_one_frag_per_moof`、`multimoof_single_group_and_dash_unchanged` 都是 ok |
| clippy | `cargo clippy --release --locked --all-targets -- -D warnings`（platform-merge） | exit 0 |
| 合併與 push | `tools/issue.py merge 235` | `MERGED PR #235 (DEF-DSN-MULTIMOOF) as 62ad90a; pushed main` |
| 驗收 2 整合測試 | `<lib 測試執行檔> --ignored --exact engine::tests::multimoof_angel_hls --nocapture --test-threads 1` | `1 passed`。`video groups [100, 100, 100] of 1500 frames; audio groups [188, 187, 188]`。影片與音訊的分段 3 都是 `moofs=3`。`frames: shown=1500 dropped=0 (0.00%) span=60.49s avg_fps=24.78` |
| 驗收 3 回歸 | `omniplay test-hls cenc 60` | `frames: shown=1500 dropped=0 (0.00%) span=60.49s avg_fps=24.78`。`moofs=1` 30 行 |
| 驗收 3 回歸 | `omniplay test-play 60` | `frames: shown=1440 dropped=0 (0.00%) span=60.50s avg_fps=23.79` |
| 驗收 4 REQ-MSV-061 | `rg 'hmac=\|psid=\|aid=\|did='`（3 個 log） | 0 筆 |
| regress | `tools/regress.sh --base <DEF-DSN-PROGRESS 的結果>` | `summary pass=16 diff=0`，exit 0 |

- `load_max`：

  | 步驟 | load_max |
  |---|---|
  | 合併 | 20.35 |
  | 整合測試 | 17.73 |
  | `test-hls` | 14.49 |
  | `test-play` | 14.20 |
  | regress | 14.83 |

- 本機有不屬於本專案的負載。結果都通過門檻，依決定 79 採用。

## 沒有驗證的項目

- Disney+ 真實串流的多組分段：由 qa 依 DSN-SYNC-1 的條件實測。預期 `avg_fps` 約 23.9，log 有 `moofs` 大於 1 的行。

## 交給 qa

- 照 issue #228 的驗收條件與 DSN-SYNC-1 的條件。
- 每個 HLS 分段多 1 行 `[engine] hls <video|audio> segment N: moofs=K`。DASH 不印。
