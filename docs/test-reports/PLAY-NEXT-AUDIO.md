# 測試報告：PLAY-NEXT-AUDIO

- **Issue／PR：** issue #309，PR #312（head `2758eab`）
- **Review：** PASS（issue #309 lead 留言）
- **合併 commit：** `57fcfb3`（`tools/issue.py merge 312`）
- **版號線：** v0.5.0
- **日期：** 2026-12-17

## 改動檔案（合併 commit 相對 main）

```
 docs/usage.md                                |  13 ++
 src/bin/omniplay/commands/browse.rs          |  17 ++-
 src/browse.rs                                | 119 ++++++++++++++--
 src/player_next.rs                           | 203 +++++++++++++++++++++++++++
 src/ui.rs                                    |  57 +++++++-
 tests/fixtures/browse/titles-next-audio.json |   3 +
```

換到下一集時沿用上一集的音軌語言與字幕（REQ-PLAY-063）。比對語言與種類，不用序號。只在換集的轉場中沿用，從詳細頁開始播放時不沿用。假資料的標題有 `"content": "angel"` 時播 Angel One（5 種音軌語言）。

## 檢查程序

1. 合併前確認 PR head 是 `2758eab`。`git merge-tree` 對 main 沒有衝突。
2. 合併經 `tools/lowload.sh --max 99 --hold 1` 取得 `nfperf.lock` 後執行（等待 1 s），再執行 `tools/issue.py merge 312`。
3. 從 `../wt/platform-merge` 複製執行檔。它的 `src`、`tests`、`Cargo.*` 和合併 commit 相同。
4. 在合併的 log 中確認驗收 1 的單元測試。
5. 照驗收 2，用 swe 的腳本執行 `browse --fake tests/fixtures/browse`。腳本搜尋「音軌測試」並播第 1 集。第 1 集換成音軌 es 與字幕 nl。之後用 `N`、倒數結束、選集面板各換集 1 次。用主 tree 的 `tools/headless.sh`，暫時的 `HOME` 與 3 個 XDG 變數，`NFVIEW_AUDIO_STATS=1`。
6. 用 `tools/regress.sh` 比較新執行檔與前次結果（DEF-FAKE-SERVICES-WRITE 合併後）。

只播 Sintel 與 Angel One。platform 沒有送 Netflix 或 Disney+ 的請求。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| build、test、clippy | `tools/issue.py merge 312`（platform-merge） | 都通過。lib 780 passed，4 ignored，0 failed（前次 769）。`omniplay` 執行檔 24 passed。log `docs/test-reports/.merge-PR-312.log` |
| 合併與 push | 同上 | `MERGED PR #312 (PLAY-NEXT-AUDIO) as 57fcfb3; pushed main` |
| 驗收 1 | `next_audio_*` 5 個、`next_subs_*` 3 個、`next_tracks_line`、`carry_audio_first`、`fake_content_field` | 11 個都是 ok |
| 第 1 集 | 音軌選單換成 es，字幕換成 nl | `audio menu: en es fr it de`。`audio track=es via=menu`，`subtitles=nl via=menu-key`。換音軌前的 stats 是 `track=en` |
| `N` 換到第 2 集 | — | `next carry audio=es subs=nl`，`next tracks audio=es audio_match=yes subs=nl subs_match=yes`。`audio menu: es en fr it de`。stats 都是 `track=es` |
| 倒數結束換到第 3 集 | — | `next: play episode=3 via=countdown`。`next tracks` 同上。stats 都是 `track=es` |
| 選集面板換到第 4 集 | `e`、下、`Enter` | `next: play episode=4 via=panel-key`。`next tracks` 同上。stats 都是 `track=es` |
| 字幕 | 第 2～4 集 | `subtitles=nl via=next`，`shown cues=26` |
| log | 1 次執行 | 結束碼 0。`panic` 0 行 |
| regress | `tools/regress.sh --bin <新> --base <前次>` | `summary pass=16 diff=0`。`load_max` 是 36.19 |
| 執行檔大小 | `ls -l` | 前次 30965448 bytes，改後 30989936 bytes，多 24488 bytes |

- swe 的第 2 次執行（音軌 de、字幕關閉、從詳細頁重新播放不沿用）這次沒有重跑，見 PR #312。

## 沒有驗證的項目

- 驗收 4：Netflix 與 Disney+ 帳號實測。由 qa 在合併後做。
