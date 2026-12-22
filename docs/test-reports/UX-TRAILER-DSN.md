# 測試報告：UX-TRAILER-DSN

- **Issue／PR：** issue #439，PR #442（head `e2926bcb`）
- **Review：** PASS（PR #442 的重審，head `e2926bcb`）
- **合併 commit：** `f66d7389`（`tools/issue.py merge 442`）
- **版號線：** v0.8.0（0.7.0 切線後合併）
- **日期：** 2026-12-22

## 改動檔案（合併 commit 相對 main）

```
 docs/design/UX-TRAILER-DSN.md                    |  92 +++++++++++++++++++++
 docs/usage.md                                    |  33 +++++++-
 src/bin/omniplay/commands/browse.rs              | 109 ++++++++++++++++++-------
 src/browse.rs                                    |  14 ++--
 src/browse_details.rs                            |  41 +++++++++-
 src/disney_catalog.rs                            | 143 ++++++++++++++++++++++++++++++++-
 src/disney_play.rs                               | 122 +++++++++++++++++++++++++++-
 src/trailer.rs                                   |  42 ++++++++++
 tests/fixtures/browse/disney-titles-trailer.json |  38 +++++++++
```

- Disney+ 的詳細頁加預告區塊（REQ-UX-086）。位置與樣式和 Netflix 的區塊相同，1 個項目。
- 預告的資料從詳細頁已經取得的 `getPage` 讀，不多送請求。
- 預告播放走 `mediaPayload` 與 CDM，和正片相同。不加密的串流判定失敗（決定 54）。不送進度與 release。
- 新假資料：9101 電影有預告，9102 影集沒有預告。

## 檢查程序

1. 第 1 次交 platform 時，#441 合併後 `src/disney_catalog.rs` 有衝突，退回 swe。swe 合併 main，保留 main 的 `current_episode`，重審 PASS。
2. 合併前確認 PR head 是 `e2926bcb`，最新 review 的 head 也是它。分支的基底是新歷史（`c895a66` 是它的祖先）。`git merge-tree` 對 main 沒有衝突。
3. 0.7.0 已切線（`release/v0.7.0` @ `db917099`），本任務是 0.8.0。
4. 確認 PR 的 Actions（`linux`、`windows`）都通過。
5. 合併前確認 `git log origin/main..main` 的作者都是 `wusung`。
6. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 442`。沒有用 `--force`。
7. 從 `../wt/platform-merge` 複製執行檔。它的 `src`、`tests`、`cdm`、`Cargo.*` 和合併 commit 相同。
8. 用新執行檔執行 `browse --fake tests/fixtures/browse`。
   - 指令加主 tree 的 `tools/headless.sh`，設 `NFVIEW_UI_LAYOUT=1` 與 `OMNIPLAY_NO_AUDIO=1`。
   - 視窗 1280×720。用暫時的 `HOME` 與 4 個 XDG 變數。
   - 搜尋完整片名，開詳細頁。
   - da：9101。dba：9101，用前次的執行檔（DEF-FLING-CLICK，`506c0495`）。
   - dn：9102。
   - dp：9101，按 `Tab` 1 次到預告項目，`Enter`，第 25 秒按 `Esc`。
9. 用 `tools/regress.sh` 比較新執行檔與前次結果（DEF-FLING-CLICK 合併後）。

只用假資料與公開測試內容。platform 沒有送服務的請求。

## 結果

第 8 步：

| 測試 | log |
|---|---|
| da（9101） | `detail trailer=yes`，`layout trailer … section=yes item=214,775,242,165` |
| dba（9101，前次） | `detail trailer=no`，`section=no item=-` |
| dn（9102） | `detail trailer=no`，`section=no item=-` |
| dp（9101 播預告） | `details focus=trailer` → `trailer start` → `play request trailer … index=0` → `play service=disney id=trailer` → `[trailer] encrypted` → `license request id=trailer` → `[video] path=cdm scheme=cenc` → `loading hide reason=frame`。`Esc`：`play end id=trailer via=Esc license released` → `trailer end reason=back` → `back from trailer … focus=trailer` |

- dp 沒有 `[events]` 的行（不送進度）。播正片時才有。
- 回到詳細頁後 `item=214,523,242,165 focus=trailer`，焦點在預告項目。
- HERO 合併後，預告項目在 y 775，1280×720 要捲動才看得到。PR 內文的點選座標（`tap=293,526`）在新版面會點到播放鍵，所以 dp 改用按鍵。

| 驗收條件 | 指令或步驟 | 結果 |
|---|---|---|
| (1)、(3) 單元測試 | `tools/issue.py merge 442`（platform-merge） | `detail_more_trailer_action`、`detail_more_without_trailer`、`detail_more_page_not_kept_sends_nothing`、`action_types_names_only`、`trailer_playback_requests`、`trailer_ad_plan_and_clear_refused`、`disney_errors_for_the_user`、`trailer_image_keys`、`disney_trailer_shares_the_account` 都 ok |
| (2) 假資料的區塊 | 第 8 步 da、dn、dba | 有預告的有區塊，沒有的沒有區塊。前次的執行檔沒有區塊 |
| (4) 解碼路徑 | 第 8 步 dp | `path=cdm scheme=cenc`，`Esc` 後 license 釋放 |
| build、test、clippy | 同 (1) | 都通過。合計 passed 1082＋28＝1110，failed 0（前次 1101）。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-442.log` |
| PR 的 Actions | `gh pr checks 442` | `linux` pass（3m30s），`windows` pass（1m52s） |
| regress | 第 9 步 | `summary pass=16 diff=0`，`load_max` 是 3.06，`lowload=1`（`--max 99 --hold 1`，決定 79） |
| 合併與 push | 同 (1) | `MERGED PR #442` 為 `f66d7389`，已 push main。作者都是 `wusung`。issue #439 已關閉 |
| 執行檔大小 | `stat` | 前次 31974056 bytes，改後 31994720 bytes |

## 其他

- 驗收 (5)（Disney+ 帳號實測）交 qa。lead 安排 Disney+ 租約。
  - log 要有 `[disney] page actions types=…` 與 `kind=trailer`。
  - 預告走 CDM，`Esc` 後 license 釋放，沒有進度請求。
- worktree `UX-TRAILER-DSN-design-223` 已刪除，分支保留。designer 的 scratchpad 沒有 build 產物。
