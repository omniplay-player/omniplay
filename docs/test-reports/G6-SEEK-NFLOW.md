# 測試報告：G6-SEEK-NFLOW

- **Issue／PR：** issue #284，PR #286（head `a72c057`）
- **Review：** PASS（issue #284 lead 留言）
- **合併 commit：** `6eaef63`（`tools/issue.py merge 286`）
- **版號線：** v0.5.0
- **日期：** 2026-12-17

## 改動檔案（合併 commit 相對 main）

```
 src/bin/omniplay/commands/disney_open.rs |   2 +-
 src/bin/omniplay/commands/test_hls.rs    |   2 +-
 src/disney_play.rs                       |   1 +
 src/engine.rs                            | 118 +++++++++++++++++++++++++++++--
 src/nfsource.rs                          | 107 +++++++++++++++++++++++++---
 src/testcontent.rs                       |   6 +-
```

Netflix 的跳轉也用低解析度軌顯示第 1 張畫面。暫停中跳轉時，第 1 張畫面之後再取主檔的畫面（refine）。

## 檢查程序

1. 合併前確認 PR head 是 `a72c057`。`git merge-tree` 對 main 沒有衝突。
2. 合併經 `tools/lowload.sh --max 99 --hold 1` 取得 `nfperf.lock` 後執行（等待 1 s），再執行 `tools/issue.py merge 286`。
3. 從 `../wt/platform-merge` 複製執行檔。它的 `src` 和合併 commit 相同。
4. 照 PR #286 驗收 2、3 執行 Sintel 的 `test-seek`。用主 tree 的 `tools/headless.sh`，暫時的 `HOME` 與 `XDG_*`，`OMNIPLAY_NO_AUDIO=1`。前次執行檔（DEF-NF-WEB-ORDER-SEARCH 合併後）與新執行檔各跑 1 次。
   - 驗收 2：`3:pause;4:seek=400;12:play;18:seek=96;22:quit`
   - 驗收 3：`3:seek=400;10:seek=96;16:pause;17:seek=716;18:seek=300;21:play;30:quit`
5. 用 `tools/regress.sh` 比較新執行檔與前次結果。

platform 沒有播 Netflix。

## 結果

| 項目 | 前次 | 改後 |
|---|---|---|
| 驗收 2：暫停中跳到 400 s | `frame_ms=461`。沒有 refine。t=12 恢復播放後才 `lowres end … back to 1920x818`，跳轉後 11709.0 ms | `frame_ms=417`。暫停中 `seek refine generation 2: 1920x818 at pts=400.000s after 960.0 ms`。恢復播放後沒有 `lowres end` |
| 驗收 2：播放中跳到 96 s | `frame_ms=1210`，`resume_ms=1210` | `frame_ms=585`，`resume_ms=585` |
| 驗收 3：播放中跳轉 2 次 | `resume_ms` 292、502。2 次都有 `lowres end` | `resume_ms` 418、668，都 ≤ 1000 ms。2 次都有 `lowres end … back to 1920x818` |
| 驗收 3：暫停中連續跳轉 2 次 | `frame_ms` 647、544。沒有 refine。恢復播放後 `lowres end`，跳轉後 6704.6 ms | `frame_ms` 710、584，都 ≤ 1000 ms。第 1 次的 refine（generation 4）被第 2 次跳轉取代。第 2 次 `seek refine generation 6: 1920x818 at pts=300.000s after 1544.4 ms` |
| 每次跳轉用低解析度軌 | 都有 `seek lowres=on` | 都有 `seek lowres=on` |
| 畫面 | 驗收 3：`shown=530 dropped=1` | 驗收 2：`shown=245 dropped=1`。驗收 3：`shown=508 dropped=1`。`decode_errors=0` |

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| build、test、clippy | `tools/issue.py merge 286`（platform-merge） | 都通過。lib 727 passed，4 ignored，0 failed（前次 725）。`omniplay` 執行檔 23 passed。log `docs/test-reports/.merge-PR-286.log` |
| 新測試 | 同上 | `engine::tests::refine_after_a_paused_lowres_seek`、`nfsource::tests::source_from_title`、`nfsource::tests::video_alternates_lower_h264_same_drm` 都是 ok |
| 合併與 push | 同上 | `MERGED PR #286 (G6-SEEK-NFLOW) as 6eaef63; pushed main` |
| log | 4 次執行 | 都執行到 `action=quit`。改後 2 次的結束碼是 0。`panic` 0 行 |
| regress | `tools/regress.sh --bin <新> --base <前次>` | `summary pass=16 diff=0`。`load_max` 是 14.44 |
| 執行檔大小 | `ls -l` | 前次 30775320 bytes，改後 30805072 bytes，多 29752 bytes |

- 前次驗收 2 的 `frame_ms=1210` 只有 1 次。改後這項是 585 ms。

## 沒有驗證的項目

- Netflix 的低解析度軌與 refine（`docs/triage/G6-SEEK-NFLOW.md` 第 7 節）：由 qa 申請租約後實測。新的 log 是 `[nfsource] video streams:`、`seek refine generation N`、`reason=refine`。
