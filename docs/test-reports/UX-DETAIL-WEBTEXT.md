# 測試報告：UX-DETAIL-WEBTEXT（第 1 段）

- **Issue／PR：** issue #426，PR #427（head `8d71dc77`）
- **Review：** PASS（PR #427 的 review，head `8d71dc77`）
- **合併 commit：** `d0a4052e`（`tools/issue.py merge 427`，含 #428 的 `8dc9cf7b`）
- **版號線：** v0.7.0（`docs/releases/next.md` 的 0.7.0 目標任務）
- **日期：** 2026-12-21

## 改動檔案（合併 commit 相對 main）

```
 docs/design/UX-DETAIL-FILL.md                |  4 +-
 docs/design/UX-DETAIL-WEBTEXT.md             | 36 +++++++++++++
 docs/usage.md                                |  9 ++--
 src/browse.rs                                |  2 +-
 src/browse_details.rs                        | 78 +++++++++++++++++-----------
 tests/fixtures/browse/titles-ux-details.json |  2 +-
```

- 播放鍵的文字照 REQ-UX-011：沒有進度是「播放」，有進度是「接續播放」。影集不寫季與集。
- 季的區塊照 REQ-UX-013：
  - 2 季以上是下拉選單。
  - 1 季是季名，點了不開選單。
  - 有季名欄位時顯示它，沒有時顯示「第 1 季」。

## 檢查程序

1. 合併前確認 PR head 是 `8d71dc77`，最新 review 的 head 也是它。分支的基底是新歷史（`c895a66` 是它的祖先）。`git merge-tree` 對 main 沒有衝突。
2. 確認任務在 `docs/releases/next.md` 的 0.7.0 目標任務。pm 的 commit `14ca360b` 隨本次合併 push。
3. 確認 PR 的 Actions（`linux`、`windows`）都通過。
4. 合併前確認 `git log origin/main..main` 的作者都是 `wusung`。
5. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 427`。沒有用 `--force`。合併在 #428 之後執行。
6. 從 `../wt/platform-merge` 複製執行檔。它的 `src`、`tests`、`Cargo.*` 和合併 commit 相同。
7. 用新執行檔執行 `browse --fake tests/fixtures/browse`。
   - 指令加主 tree 的 `tools/headless.sh`，設 `NFVIEW_UI_LAYOUT=1` 與 `OMNIPLAY_NO_AUDIO=1`。
   - 視窗 1280×720。
   - 用暫時的 `HOME` 與 4 個 XDG 變數。
   - 搜尋完整片名，開詳細頁，截圖。
   - w1：89201（電影，沒有進度）。
   - w2：89202（電影，有進度）。
   - w3：89203（影集，看到第 1 季第 3 集），在播放鍵按 `Enter`。
   - w4：89204（影集，1 季，有季名）。
   - w6：89204，點季名（`tap=930,463`）。
   - w7：89203，點下拉選單（`tap=1007,463`），再點「第 2 季」（`tap=960,524`）。
8. 用 `tools/regress.sh` 比較新執行檔與前次結果（DEF-TRAILER-MANIFEST 合併後）。

只用假資料與公開測試內容。platform 沒有送服務的請求。

## 結果

第 7 步：

| 測試 | 結果 |
|---|---|
| w1（89201） | 播放鍵是「播放」。`progress=-` |
| w2（89202） | 播放鍵是「接續播放」。`progress=0.333:30 分鐘/90 分鐘` |
| w3（89203） | 播放鍵是「接續播放」，沒有季與集。`season=menu`，選單顯示「第 1 季」。log：`play pick season=1 episode=3 id=89203103 resume=true`。`Enter` 後：`play request id=89203103 title=89203` |
| w4（89204） | `season=name`，右邊是季名「範例影集」。log：`play pick season=1 episode=1 id=89204101 resume=false` |
| w6（89204） | 點季名後的截圖和 w4 逐位元相同。沒有開選單 |
| w7（89203） | 選單有「第 1 季」「第 2 季」。`t=11.037` 有 `season index=1 number=2`，`t=11.542` 有 `page=episodes ready ms=504 season=2 count=4`（0.5 秒） |

| 驗收條件 | 指令或步驟 | 結果 |
|---|---|---|
| 1. REQ-UX-011 播放鍵 | 第 7 步 w1～w3，單元測試 `button_text_and_play` | 3 種情況的文字都相符。影集的播放鍵播第 3 集（`89203103`） |
| 2. REQ-UX-013 2 季切換 | 第 7 步 w7，單元測試 `season_menu_and_episodes` | 切到第 2 季，0.5 秒後集清單更新（4 集） |
| 2. REQ-UX-013 1 季 | 第 7 步 w4、w6，單元測試 `season_name_from_data` | 顯示季名，點了不開選單。拿掉季名欄位時顯示「第 1 季」由單元測試檢查 |
| 3. build、test、clippy | `tools/issue.py merge 427`（platform-merge） | 都通過。lib passed 1011，failed 0，ignored 4，其他 24 passed，合計 1035（前次 1034）。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-427.log` |
| 3. PR 的 Actions | `gh pr checks 427` | `linux` pass（3m21s），`windows` pass（1m32s） |
| 3. regress | 第 8 步 | `summary pass=16 diff=0`，`load_max` 是 37.38，`lowload=1`（`--max 99 --hold 1`，決定 79） |
| 合併與 push | 同條件 3 | `MERGED PR #427` 為 `d0a4052e`，已 push main。作者都是 `wusung`。issue #426 由 PR 內文的 `Closes #426` 關閉 |
| 執行檔大小 | `stat` | 前次 31848720 bytes，改後 31830240 bytes |

## 其他

- 這是第 1 段，只用假資料。Netflix 的季名在後續任務 UX-DETAIL-WEBTEXT-NF。
- 第 1 次用鍵盤操作季選單時，按鍵送到播放鍵，開始播放。改用點選，見 w7。這是測試腳本的問題，不是程式的問題。
