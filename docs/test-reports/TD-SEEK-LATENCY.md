# 測試報告：TD-SEEK-LATENCY

- **Issue／PR：** issue #57，PR #100（head `1972b2c`）
- **Review：** PASS（PR #100 留言）
- **合併 commit：** `e8ef96f`（`tools/issue.py merge 100`，父 commit `e293066`）
- **版號線：** v0.3.0
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-14

## 改動檔案（合併 commit 相對 main）

```
 docs/perf/seek.md            | 232 +++++++++++++++++++++++++++++++++++++++++++
 src/engine.rs                | 189 +++++++++++++++++++++++++++++++++--
 tools/perf/conn-curl.sh      |  18 ++++
 tools/perf/seek-trace-sum.py |  64 ++++++++++++
 tools/perf/seek-trace.sh     |  29 ++++++
 tools/perf/sintel-frag.py    | 117 ++++++++++++++++++++++
 6 files changed, 642 insertions(+), 7 deletions(-)
```

`NFVIEW_SEEK_TRACE=1` 時，每次跳轉印 1 行 `[seek-trace]`，列出各段的毫秒數。`docs/perf/seek.md` 寫量測結果、超過 1000 ms 的主因與修正方案。

## 檢查程序

1. 確認主 tree 暫存區是空的，而且沒有進行中的合併。
2. 執行 `tools/issue.py merge 100`。
3. 在主 tree 重新 build，跑 clippy、sttc lint。
4. 用主 tree 的 `tools/headless.sh` 跑一行試播，設與不設 `NFVIEW_SEEK_TRACE` 各 1 次。這是功能檢查，不判定延遲，所以不經 `lowload.sh`。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 265 passed，1 ignored，另 1 passed，0 failed |
| 合併與 push | `tools/issue.py merge 100` | `MERGED PR #100 (TD-SEEK-LATENCY) as e8ef96f; pushed main` |
| 驗收條件 5（clippy） | `cargo clippy --release --all-targets -- -D warnings` | exit 0。沒有警告。`src/engine.rs:2853` 的警告已修正 |
| 驗收條件 4 | `sttc_lint docs/perf/seek.md` | `0 finding(s)` |
| 一行試播（有 trace） | `NFVIEW_SEEK_TRACE=1 tools/headless.sh ./target/release/nfview test-seek '3:seek=400;8:seek=716;13:quit'` | exit 0。2 行 `[seek-trace]`，見下方 |
| 驗收條件 5（沒有 trace） | 同上，不設 `NFVIEW_SEEK_TRACE` | exit 0。0 行 `[seek-trace]`。`[seek]` 行的欄位和之前相同 |
| core dump | `coredumpctl list --since -5min` | 沒有項目 |

```
[seek-trace] target=400.000 v_locate=0.4 v_req=0.4 v_ttfb=309.8 v_moof=310.0 v_cdm=310.9 v_frag=1298.2 v_dec=563.7 v_frame=565.1 v_bytes=1719426 v_fed=2 a_locate=1.5 a_req=1.5 a_ttfb=372.6 a_moof=372.6 a_cdm=372.9 a_frag=596.8 a_pcm=384.6 a_bytes=67622 shown=585.6 ready=585.6 start=585.6 resume=632.4
[seek-trace] target=716.000 v_locate=1.7 v_req=1.7 v_ttfb=246.3 v_moof=247.2 v_cdm=247.4 v_frag=1412.7 v_dec=894.9 v_frame=898.5 v_bytes=2039372 v_fed=2 a_locate=1.7 a_req=1.7 a_ttfb=253.5 a_moof=253.7 a_cdm=255.7 a_frag=444.5 a_pcm=446.7 a_bytes=70431 shown=918.3 ready=918.3 start=918.3 resume=970.3
```

- `[seek-trace]` 行沒有網址。
- 驗收條件 1～3（15 次量測、各段加總與 `resume_ms` 相差 < 10%、主因）的數值在 `docs/perf/seek.md`。platform 沒有重量。

## lead 決定 50：merge 加上 clippy

本任務修正了 `src/engine.rs:2853`，clippy 已沒有警告。所以 platform 在 `tools/issue.py merge` 的 build、test 之後加上 `cargo clippy --release --locked --all-targets -- -D warnings`。clippy 有警告時不合併。`docs/workflow/issues.md` 的合併步驟同步更新。在 `../wt/platform-merge` 先跑過 1 次，exit 0。

## 交給 qa

- 研究與量測工具任務，播放行為沒有改。驗收數值以 `docs/perf/seek.md` 為準。是否需要 qa 核對，由 pm 判定。
- 後續：G6-SEEK-FIX2（lead 決定 64，pm 改列 v0.3.1）。
