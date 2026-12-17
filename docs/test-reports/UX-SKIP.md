# 測試報告：UX-SKIP

- **Issue／PR：** issue #325，PR #327（head `10ae619`）
- **Review：** 第 2 次 PASS（issue #325 lead 留言）
- **合併 commit：** `733d4ed4`（`tools/issue.py merge 327`）
- **版號線：** v0.5.0
- **日期：** 2026-12-17

## 改動檔案（合併 commit 相對 main）

```
 docs/usage.md                             |  26 ++++
 src/browse.rs                             |  56 +++++++-
 src/browse_details.rs                     |   2 +-
 src/catalog.rs                            |  11 ++
 src/disney_catalog.rs                     |   2 +
 src/lib.rs                                |   1 +
 src/player_next.rs                        |  41 ++++++
 src/player_skip.rs                        | 231 ++++++++++++++++++++++++++++++
 src/theme.rs                              |  30 ++++
 src/ui.rs                                 |   5 +
 tests/fixtures/browse/titles-ux-skip.json |   5 +
```

播放到片頭區間時，右下出現「跳過片頭（Enter）」按鈕。點按鈕或按 `Enter`，跳到片頭結束的位置。片頭資料目前只有假資料有，Netflix 與 Disney+ 一律是 None。`src/player_next.rs` 在 Scope 以外，只加 1 個唯讀函式，swe 已在 issue 說明理由。

## 檢查程序

1. 合併前確認 PR head 是 `10ae619`，分支的基底是新歷史（`c895a66` 是它的祖先）。`git merge-tree` 對 main 沒有衝突。PR 的 Actions（`linux`、`windows`）都通過。
2. 合併前確認 `git log origin/main..main` 的作者都是 `wusung`。
3. 合併經 `tools/lowload.sh --max 99 --hold 1` 取得 `nfperf.lock` 後執行，再執行 `tools/issue.py merge 327`。
4. 從 `../wt/platform-merge` 複製執行檔。它的 `src`、`tests`、`Cargo.*` 和合併 commit 相同。
5. 用新執行檔執行 `browse --fake tests/fixtures/browse` 4 次。指令都加主 tree 的 `tools/headless.sh`，設 `NFVIEW_UI_LAYOUT=1` 與 `OMNIPLAY_NO_AUDIO=1`，用暫時的 `HOME` 與 4 個 XDG 變數。共用的開頭是 `2:key=enter;4:key=slash;5:text=片頭測試電影;8:key=down;9:key=enter;12:key=enter`：
   - a（按 `Enter`）：開頭加 `16:key=enter;27:shot=a-btn.png;28:key=enter;31:shot=a-after.png`。
   - b（點按鈕）：開頭加 `27:tap=1166,570`。
   - c（不操作）：開頭加 `60:key=q`。
   - d（沒有片頭）：搜尋「沒有片頭」，其他同開頭，加 `76:key=q`。
6. 用 `tools/regress.sh` 比較新執行檔與前次結果（UX-SPEED 合併後）。

腳本的時間是 browse 的時間。`[ui] t=` 是播放器的時間，從播放器開啟算起，比 browse 晚約 12.5 秒。

只用假資料與 Sintel。platform 沒有送服務的請求。

## 結果

| 驗收條件 | 指令或步驟 | 結果 |
|---|---|---|
| 1. 出現 | a、b、c | `[ui] skip intro: 10-40s`。按鈕在位置 10.001、10.001、10.000 秒出現，1 秒內 |
| 1. 按 `Enter` 跳過 | a | `skip intro hide=12.136 reason=skip`，`seek via=skip-intro-Enter target=40.000`，`seek frame shown pts=40.000 ... pos=40.000`。誤差 0 |
| 1. 點按鈕跳過 | b | `skip intro hide=10.944 reason=skip`，`seek via=skip-intro-click target=40.000`，`seek frame shown pts=40.000`。誤差 0，沒有 `pause via=click` |
| 1. 不操作 | c | `skip intro hide=40.001 reason=end`，41 秒前消失 |
| 1. 沒有片頭 | d | `[ui] skip intro: (none)`，`mono t=60.0s play=60.000s`，整段沒有 `skip intro show` |
| 2. 按鈕沒顯示時按 `Enter` | a 的 `16:key=enter`（播放器時間約 3.5 秒） | 沒有 `seek` 行，行為不變 |
| 2. 截圖 | a 的 `a-btn.png` | 按鈕在 x 1076～1256、y 550～590，右下、控制列上方。只有文字「跳過片頭（Enter）」。底色是 rgb(55, 55, 55)。R、G、B 差 3 以上的像素只在 4 個圓角，是影片透出的顏色 |
| 2. 只用按鍵 | a | 只用 `key=` 與 `text=` 操作，跳到 40.000 秒 |
| 3. 單元測試 | `tools/issue.py merge 327` 的 log | `player_skip::tests` 的 5 個（`intro_range`、`shows_in_the_intro_and_hides_at_the_end`、`no_intro_no_button`、`skip_goes_to_the_end_once`、`enter_only_while_shown`）與 `browse::tests::skip_intro_from_fixture` 都是 ok |
| 4. build、test、clippy | 同上（platform-merge） | 都通過。lib 811 passed，4 ignored，0 failed（前次 803，多 8 個新測試）。`omniplay` 執行檔 24 passed。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-327.log` |
| 4. regress | `tools/regress.sh --bin <新> --base <前次>` | `summary pass=16 diff=0`。`load_max` 是 37.08 |
| 4. PR 的 Actions | `gh pr checks 327` | `linux` pass（3m9s），`windows` pass（1m45s） |
| log | 4 次執行 | 每次都有 `play end ... license released`。`panic` 0 行。結束碼 124 是 platform 設的 `timeout` |
| 合併與 push | 同條件 4 | `MERGED PR #327 (UX-SKIP) as 733d4ed4; pushed main`。作者都是 `wusung` |
| 執行檔大小 | `ls -l` | 前次 31108640 bytes，改後 31118272 bytes，多 9632 bytes |

截圖在 platform 的 scratchpad：`a-btn.png`、`a-after.png`。

## 其他

- PR 的影集與選集面板情境，platform 沒有重做。結果見 PR #327 的內文。
- swe-169 的 scratchpad 有 `target/`（約 1.6 GB）與執行檔，platform 已刪除。
- 這是 v0.5.0 的最後 1 個目標任務。合併後 platform 執行 `cut 0.5.0` 與 `rc 0.5.0`。
