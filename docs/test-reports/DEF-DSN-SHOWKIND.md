# 測試報告：DEF-DSN-SHOWKIND

- **Issue／PR：** issue #232，PR #237（head `e5c361b`）
- **Review：** PASS（issue #232 lead 留言）
- **合併 commit：** `4ec81d7`（`tools/issue.py merge 237`）
- **版號線：** v0.4.0
- **日期：** 2026-12-16

## 改動檔案（PR）

```
 src/browse.rs                                   | 241 ++++++++++++++++++++++--
 src/disney_catalog.rs                           |  14 ++
 tests/fixtures/browse/disney-titles-showkind.json |  69 +++++++
```

Disney+ 詳細頁：詳細資料的種類和首頁卡片不同時，以詳細資料為準。影集時抓季與集，電影時清除季與集。種類改變時印 1 行 `page=details kind=<種類> (card=<卡片種類>) id=<id>`。

## 檢查程序

1. 合併前確認 PR head 是 `e5c361b`。
2. 合併經 `tools/lowload.sh --max 99 --hold 1` 取得 `nfperf.lock` 後執行（等待 2 s），再執行 `tools/issue.py merge 237`。
3. base 是 DEF-DSN-MULTIMOOF 合併後的 `omniplay`（`62ad90a`）。新版是 platform-merge 的 `omniplay`（`7dab4e9`，和 `4ec81d7` 只差 `docs`、`tasks`、`handoff`）。
4. 每次用新的暫時 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME`，並設定 `OMNIPLAY_NO_AUDIO=1`。開視窗的指令加主 tree 的 `tools/headless.sh`。只用 `--fake` 與公開測試內容，沒有送 Disney+ 或 Netflix 的請求。
5. 比對 log 前，去掉時間欄位、播放秒數與暫時路徑，再排序。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 572 passed，4 ignored，0 failed（合併前 564）。`omniplay` 執行檔 19 passed（和合併前相同） |
| T1～T6 | 同上 | `showkind_card_movie_details_show`、`showkind_card_show_details_movie`、`showkind_late_seasons_dropped`、`showkind_details_unknown_keeps_card`、`showkind_stale_details_reply`、`showkind_relogin_play_waits_for_episodes`、`showkind_netflix_unchanged` 都是 ok |
| clippy | `cargo clippy --release --locked --all-targets -- -D warnings`（platform-merge） | exit 0 |
| 合併與 push | `tools/issue.py merge 237` | `MERGED PR #237 (DEF-DSN-SHOWKIND) as 4ec81d7; pushed main` |
| 播放不變 | 沒有 `profiles.json`，選片畫面選片播放、Esc，base 與新版 | 2 個都 exit 0，185 行。`license released` 都是 1 次。去掉時間欄位後 0 行差異 |
| AC2 `--fake` | PR 的按鍵腳本（`/` 搜尋「潮汐對照組」，開詳細頁，播放），新版 | exit 0。log 依序是 `page=details open ... kind=movie`、`page=details kind=show (card=movie)`、`seasons count=2`、`page=episodes ready season=1 count=3`、`play request id=entity-...-000000009101`（第 1 季第 1 集），`license released` 1 次。截圖 `2-details.png` 有「2 季」、季選單「第 1 季」「第 2 季」、第 1～3 集 |
| AC2 `--fake` | 同上，base | 搜尋 0 筆。base 的假資料不讀新增的檔案，無法重現。3 次 `q` 在搜尋頁沒有結束程式，180 秒後 `timeout` 結束（exit 124）。不是新版的問題 |
| 敏感字串 | `rg 'hmac=\|psid=\|aid=\|did=\|eyJ\|Bearer'`（4 個 log） | 0 筆 |
| regress | `tools/regress.sh --base <DEF-DSN-MULTIMOOF 的結果>` | `summary pass=16 diff=0`，exit 0 |

- `load_max` 是 26.91（合併）與 16.62（regress），本機有不屬於本專案的負載。結果都通過門檻，依決定 79 採用。

## 沒有驗證的項目

- 真實的「暴君」（卡片是電影，詳細資料是影集）：由 qa 在帳號實測時確認。
- 卡片的 `title_ref`（triage 第 3.2 節）不在本任務，等 DSN-ACCT-1。

## 交給 qa

- 照 issue #232 的驗收條件，併進 Disney+ 帳號實測。
- 詳細頁的種類改變時，log 多 1 行 `page=details kind=<種類> (card=<卡片種類>) id=<id>`。
