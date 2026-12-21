# 測試報告：NF-AUDIO-PREF

- **Issue／PR：** issue #389，PR #390（head `5f271815`）
- **Review：** PASS（issue #389 lead 留言）
- **合併 commit：** `d4f5e388`（`tools/issue.py merge 390`）
- **版號線：** v0.6.0（pm 在 `d5476885` 加進目標任務）
- **日期：** 2026-12-19

## 改動檔案（合併 commit 相對 main）

```
 src/netflix.rs  |  13 +++---
 src/nfsource.rs | 136 ++++++++++++++++++++++++++++++++++++--------------------
```

Netflix 的預設音軌改成 manifest 順序中第 1 條可以播放的一般音軌：不是 `ASSISTIVE`，而且有 `heaac*` 串流。不再限定 `isNative`。log 新增 1 行 `[nfsource] audio default lang=<語言> index=<序號> native=<yes|no>`，不印片名與 id。`src/netflix.rs` 只改 2 個測試的期望值。

## 檢查程序

1. 合併前確認 PR head 是 `5f271815`，分支的基底是新歷史（`c895a66` 是它的祖先）。`git merge-tree` 對 main 沒有衝突。PR 的 Actions（`linux`、`windows`）都通過。
2. 確認任務已在 `docs/releases/next.md` 的 0.6.0 目標任務（`d5476885`）。
3. 合併前確認 `git log origin/main..main` 的作者都是 `wusung`。
4. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 390`。
5. 從 `../wt/platform-merge` 複製執行檔。它的 `src`、`tests`、`Cargo.*` 和合併 commit 相同。
6. 用 `tools/regress.sh` 比較新執行檔與前次結果（DEF-CARD-CLICK-THROUGH 合併後）。

改動只影響 Netflix 的音軌選擇。驗收用假的 manifest 單元測試。platform 沒有送服務的請求，也沒有播 Netflix。

## 結果

| 驗收條件 | 指令或步驟 | 結果 |
|---|---|---|
| 1. 4 種音軌清單 | `cargo test` | `default_audio_is_first_in_manifest_order` 是 ok。涵蓋第 1 條非原文、第 1 條 `ASSISTIVE`、全部 `ASSISTIVE`、原文在後面 |
| 1. 引擎的音軌順序 | `cargo test` | `event_streams_follow_engine_audio_order`、`pick_streams_regression` 都是 ok |
| 2. log 的音軌選擇行 | `cargo test` | `audio_tracks_and_default` 是 ok |
| 3. Netflix 實測 | qa | 合併後申請租約 |
| 4. build、test、clippy | `tools/issue.py merge 390`（platform-merge） | 都通過。lib 888 passed，4 ignored，0 failed（前次 888，測試數量不變）。`omniplay` 執行檔 24 passed。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-390.log` |
| 4. regress | 第 6 步 | `summary pass=16 diff=0`。`load_max` 是 56.13 |
| 4. PR 的 Actions | `gh pr checks 390` | `linux` pass（3m2s），`windows` pass（1m26s） |
| 合併與 push | 同條件 4 | `MERGED PR #390 (NF-AUDIO-PREF) as d4f5e388; pushed main`。作者都是 `wusung` |
| 執行檔大小 | `ls -l` | 前次 31325912 bytes，改後 31326544 bytes |

## qa 實測時注意

- 播 1 部清單第 1 條不是原文的電影。例如先在網頁版把語言換成別的語言。
- 確認 log 的 `audio default` 行是 `index=0`，而且語言和網頁版的設定相同。
- 測完把網頁版的音軌換回原本的預設。
- 可以和 NF-OBS-NEXT 的 (a)～(c) 同一次做。

## 其他

- swe-198 的 worktree 已刪除（分支保留）。它的 scratchpad 沒有 build 產物，不用清理。
