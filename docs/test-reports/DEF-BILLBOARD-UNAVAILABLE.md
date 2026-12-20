# 測試報告：DEF-BILLBOARD-UNAVAILABLE

- **Issue／PR：** issue #406，PR #407（head `81beaa2b`）
- **Review：** PASS（issue #406 lead 留言）
- **合併 commit：** `1d985d0f`（`tools/issue.py merge 407`）
- **版號線：** v0.6.0（pm 在 `69feab49` 加進目標任務）
- **日期：** 2026-12-20

## 改動檔案（合併 commit 相對 main）

```
 docs/usage.md                                 |  32 +++-
 src/browse.rs                                 |  34 +++-
 src/browse_details.rs                         |   2 +-
 src/browse_home.rs                            | 132 ++++++++++++++--
 src/catalog.rs                                | 218 +++++++++++++++++++++++---
 src/catalog_pinot.rs                          |  72 ++++++++-
 tests/fixtures/browse/billboard-variants.json |   6 +
```

主打片的 2 個缺陷（lead 決定 134）：

- 主打片是季、集或預告時：有影集的連結就換成那部影集。沒有連結就不顯示主打區。季、集、預告的 id 不會交給播放流程。
- 主打片還沒上線時（`availability` 的 `isPlayable` 是 false）：主打區只有「更多資訊」，焦點只在這個鍵。
- `availability` 和主打片在同 1 個請求讀取，請求數不變。
- 新增假資料 `tests/fixtures/browse/billboard-variants.json`，有 4 種變體：
  - `season_show_ref`：季有影集的連結（`__ref`）。
  - `season_show_inline`：季有影集的連結（內嵌）。
  - `season_no_show`：季沒有影集的連結。
  - `not_playable`：還沒上線的電影。

## 檢查程序

1. 合併前確認 PR head 是 `81beaa2b`，分支的基底是新歷史（`c895a66` 是它的祖先）。`git merge-tree` 對 main 沒有衝突。
2. 確認任務已在 `docs/releases/next.md` 的 0.6.0 目標任務（`69feab49`）。
3. 等 PR 的 Actions（`linux`、`windows`）都通過。
4. 合併前確認 `git log origin/main..main` 的作者都是 `wusung`。
5. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 407`。
6. 從 `../wt/platform-merge` 複製執行檔。它的 `src`、`tests`、`Cargo.*` 和合併 commit 相同。
7. 用新執行檔執行 `browse --fake` 6 次。
   - 指令加主 tree 的 `tools/headless.sh`，設 `NFVIEW_UI_LAYOUT=1` 與 `OMNIPLAY_NO_AUDIO=1`。
   - 用暫時的 `HOME` 與 4 個 XDG 變數。
   - 假資料：把 `tests/fixtures/browse` 複製到 scratchpad，刪除 `profiles.json`。再用 `jq` 把 `home-ux.json` 的 `billboard` 換成 1 種變體。
   - 4 種變體各跑 1 次，腳本相同：`3:shot;4:key=up;5:shot;6:key=right;7:shot;8:key=enter;10:shot`。
   - 另跑 2 次：`season_show_ref` 按「播放」，`not_playable` 按左方向鍵後按 `Enter`。
8. 用 `tools/regress.sh` 比較新執行檔與前次結果（DEF-PLAY-DIRECT-EDGES 合併後）。

只用假資料。platform 沒有送服務的請求。

## 結果

第 7 步：

| 變體 | log（摘要） | 截圖 |
|---|---|---|
| `season_show_ref` | `billboard service=netflix id=81001`。上方向鍵 `focus billboard=play`，右方向鍵 `focus billboard=info`。`Enter`：`billboard info id=81001`、`page=details open id=81001 kind=show` | 主打區是影集 Copper Signal 2，有「播放」與「更多資訊」 |
| `season_show_inline` | 同上 | 同上 |
| `season_no_show` | `billboard service=netflix none`。上方向鍵 `focus bar=home` | 沒有主打區，首頁從 Netflix 分區的第 1 排開始 |
| `not_playable` | `billboard service=netflix id=81005 buttons=info`。上方向鍵與右方向鍵都是 `focus billboard=info`。`Enter`：`billboard info id=81005`、`page=details open id=81005 kind=movie` | 主打區只有「更多資訊」，焦點框在這個鍵 |
| `season_show_ref` 按「播放」 | `billboard play id=81001`、`play direct load id=81001 kind=show`、`play request id=95001000 title=81001 direct=true`。`license request` 1 次，`license released` 1 次，`page=home back from play` | — |
| `not_playable` 按左方向鍵、`Enter` | 左方向鍵後仍是 `focus billboard=info`。`Enter` 開 81005 的詳細頁 | — |

判讀：

- 6 次的結束碼都是 0，`panic` 0 行，都正常結束（`quit via=Q`）。
- 播放的 `title` 是影集 81001。log 沒有季的 id 91011。
- `not_playable` 的 2 次都沒有 `play request` 與 `billboard play` 行。
- 假目錄不印 `[catalog] billboard:` 行（`season mapped to show`、`skipped kind=`、`not playable cause=`）。這 3 種 log 由單元測試驗。

| 驗收條件 | 指令或步驟 | 結果 |
|---|---|---|
| 1. 季、集、預告 → 影集，或不顯示主打區 | 第 7 步，單元測試 | 見上表。`promoted_season_to_show`、`billboard_season_mapped_to_show`、`billboard_season_skipped`、`billboard_season_variants` 都是 ok |
| 2. `availability` 共用解析 | `cargo test` | `availability_parse` 是 ok。簽章沒有 `g` 參數，理由寫在 PR #407（`availability` 是內嵌的 atom） |
| 3. 同 1 個請求多讀 `availability` | `cargo test` | `home_billboard_rows` 是 ok（loco 路徑數 6 → 7） |
| 4. 不能播放時只有「更多資訊」 | 第 7 步，單元測試 | 見上表。`billboard_not_playable`、`billboard_not_playable_info_only` 都是 ok |
| 5. `browse --fake` 截圖 | 第 7 步 | 4 種變體都有截圖 |
| 6. build、test、clippy | `tools/issue.py merge 407`（platform-merge） | 都通過。lib 925 passed，4 ignored，0 failed（前次 918）。`omniplay` 執行檔 24 passed。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-407.log` |
| 6. PR 的 Actions | `gh pr checks 407` | `linux` pass（3m3s），`windows` pass（1m43s） |
| regress | 第 8 步 | `summary pass=16 diff=0`。`load_max` 是 83.66 |
| 合併與 push | 同條件 6 | `MERGED PR #407 (DEF-BILLBOARD-UNAVAILABLE) as 1d985d0f; pushed main`。作者都是 `wusung` |
| 執行檔大小 | `ls -l` | 前次 31407384 bytes，改後 31394720 bytes |

## 其他

- PR 改了 Scope 外的 1 行：`src/browse_details.rs` 的測試斷言，只改測試。
- qa：主打區是季時，看 `[catalog] billboard: season mapped to show` 或 `skipped kind=Season keys=...`。主打片還沒上線時，看 `not playable cause=` 與 `buttons=info`。這 2 種要 Netflix 實際的主打片，由 qa 執行。
- swe-207 的 worktree 已刪除（分支保留）。它的 scratchpad 沒有 build 產物，不用清理。
