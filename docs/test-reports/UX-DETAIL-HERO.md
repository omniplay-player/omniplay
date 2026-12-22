# 測試報告：UX-DETAIL-HERO

- **Issue／PR：** issue #430，PR #432（head `7e31d876`）
- **Review：** PASS（PR #432 的 review，head `7e31d876`）
- **合併 commit：** `36109584`（`tools/issue.py merge 432`）
- **版號線：** v0.8.0（0.7.0 切線後合併）
- **日期：** 2026-12-22

## 改動檔案（合併 commit 相對 main）

```
 docs/design/UX-DETAIL-HERO.md             | 174 ++++++++++++++++++++
 docs/usage.md                             |  24 ++-
 src/browse.rs                             |  21 ++-
 src/browse_details.rs                     | 356 ++++++++++++++++++++++++++++++++++------
 src/catalog.rs                            |   5 +
 src/theme.rs                              |  84 +++++++---
 tests/fixtures/browse/gen-ux-hero.py      | 113 +++++++++++++
 tests/fixtures/browse/logos/l0.png        | Bin 0 -> 1755 bytes
 tests/fixtures/browse/logos/l1.png        | Bin 0 -> 1777 bytes
 tests/fixtures/browse/titles-ux-hero.json | 107 ++++++++++++
```

- 詳細頁上方加 16:9 的圖片區。窄版（寬度 < 1280）面板 850 寬，寬版 917 寬。
- 片名圖（REQ-UX-084）：有 `logo` 時畫圖，沒有時畫文字片名。目前只有假資料有 `logo`。
- 關閉鍵改成圓形 X（36×40，距面板上緣、右緣各 16）。
- 新假資料 89901～89903（`titles-ux-hero.json`）。

## 檢查程序

1. 合併前確認 PR head 是 `7e31d876`，最新 review 的 head 也是它。分支的基底是新歷史（`c895a66` 是它的祖先）。`git merge-tree` 對 main 沒有衝突。
2. 0.7.0 已切線（`release/v0.7.0` @ `db917099`），本任務是 0.8.0。pm 的切線交接單列了合併順序。
3. 確認 PR 的 Actions（`linux`、`windows`）都通過。
4. 合併前確認 `git log origin/main..main` 的作者都是 `wusung`。
5. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 432`。沒有用 `--force`。 切線後第 1 個合併。
6. 從 `../wt/platform-merge` 複製執行檔。它的 `src`、`tests`、`cdm`、`Cargo.*` 和合併 commit 相同。
7. 用新執行檔執行 `browse --fake tests/fixtures/browse`。
   - 指令加主 tree 的 `tools/headless.sh`，設 `NFVIEW_UI_LAYOUT=1` 與 `OMNIPLAY_NO_AUDIO=1`。
   - 用暫時的 `HOME` 與 4 個 XDG 變數。
   - 搜尋完整片名，開詳細頁，第 11 秒截圖。
   - 89901、89902、89903 各用窄版 1248×720 與寬版 1280×720 開 1 次。
8. 用 `tools/regress.sh` 比較新執行檔與前次結果（DEF-PAUSE-EXPIRE 合併後）。

只用假資料與公開測試內容。platform 沒有送服務的請求。

## 結果

第 7 步（layout 行）：

| 片 | 窄版 1248×720 | 寬版 1280×720 |
|---|---|---|
| 89901 | `kind=logo`，`hero_title=logo:247,372,340,91` | `kind=logo`，`hero_title=logo:230,401,367,98` |
| 89902 | `kind=logo`，`hero_title=logo:247,342,340,91` | `kind=logo`，`hero_title=logo:230,371,367,98` |
| 89903 | `kind=text`，`hero_title=text:247,396,391,37` | `kind=text`，`hero_title=text:230,432,391,37` |

- 窄版：`panel=199,112,850,608`，`hero=199,112,850,479`，`close=997,128,36,40:36`，`hero_band=narrow`。
- 寬版：`panel=182,112,917,608`，`hero=182,112,917,517`，`close=1047,128,36,40:36`，`hero_band=wide`。
- 6 組值和 PR 內文的表相同。
- 寬版 89901 的截圖：上方是背景圖與漸層，左下是片名圖、播放鍵、我的清單，右上是圓形 X。

| 驗收條件 | 指令或步驟 | 結果 |
|---|---|---|
| REQ-UX-084 (1)、(2) 片名圖與文字片名 | 第 7 步，單元測試 `hero_logo_box` | 有 `logo` 的 2 部畫圖，沒有的畫文字 |
| REQ-STY-011 版面 | 第 7 步，單元測試 `hero_layout`、`hero_close_button`、`focus_scrolls_page_720` | 面板、圖片區、片名左緣 48、關閉鍵位置和規格相同 |
| build、test、clippy | `tools/issue.py merge 432`（platform-merge） | 都通過。合計 passed 1028＋24＝1052（前次 1048），failed 0。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-432.log` |
| PR 的 Actions | `gh pr checks 432` | `linux` pass（3m59s），`windows` pass（2m5s） |
| regress | 第 8 步 | `summary pass=16 diff=0`，`load_max` 是 14.48，`lowload=1`（`--max 99 --hold 1`，決定 79） |
| 合併與 push | 同 build | `MERGED PR #432` 為 `36109584`，已 push main。作者都是 `wusung`。issue #430 已關閉 |
| 執行檔大小 | `stat` | 31931744 bytes → 31931648 bytes |

## 其他

- REQ-UX-084 (3)（版本標示）在第 2 段做。
- Netflix 與 Disney+ 沒有 `logo`，真實資料一律畫文字片名。qa 用真實資料確認圖片區與關閉鍵。
- worktree 已刪除，分支保留。scratchpad 的 build 產物已刪除。
