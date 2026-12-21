# 測試報告：UX-DETAIL-FILL

- **Issue／PR：** issue #379，PR #380（head `49862068`，合併 main 後重審）
- **Review：** PASS（issue #379 lead 留言）
- **合併 commit：** `9c9e0fb7`（`tools/issue.py merge 380`）
- **版號線：** v0.7.0（`docs/releases/next.md` 的 0.7.0 目標任務。`release/v0.6.0` 已切線）
- **日期：** 2026-12-21

## 改動檔案（合併 commit 相對 main）

```
 docs/design/UX-DETAIL-FILL.md                | 163 ++++++++
 docs/usage.md                                |  33 +-
 src/browse.rs                                |  33 +-
 src/browse_details.rs                        | 597 +++++++++++++++++++++++----
 src/catalog.rs                               |  26 ++
 src/disney_catalog.rs                        |   2 +
 src/theme.rs                                 |  83 +++-
 tests/fixtures/browse/titles-ux-details.json |   4 +-
```

詳細頁補齊（REQ-UX-011、077、078、079，REQ-UX-012、013、067 不退步）：

- 播放鍵：有進度時寫「接續播放」。影集另寫季與集。
- 片名下方有進度條與「N 分鐘/M 分鐘」。沒有進度時不畫，不留空位。
- 左欄第 1 行：年份、長度或種類文字、畫質框。第 2 行：分級框與分級原因。
- 按鈕列：播放鍵、加入清單。評分沒有服務支援，不顯示。
- Netflix 與 Disney+ 的新欄位一律空值，只有假資料有值。

## 檢查程序

1. 合併前確認 PR head 是 `49862068`，分支的基底是新歷史（`c895a66` 是它的祖先）。`git merge-tree` 對 main 沒有衝突。
2. 確認任務在 `docs/releases/next.md` 的 0.7.0 目標任務。
3. 確認 PR 的 Actions（`linux`、`windows`）都通過。
4. 合併前確認 `git log origin/main..main` 的作者都是 `wusung`。
5. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 380`。
6. 從 `../wt/platform-merge` 複製執行檔。它的 `src`、`tests`、`Cargo.*` 和合併 commit 相同。
7. 用新執行檔執行 `browse --fake tests/fixtures/browse` 6 次。
   - 指令加主 tree 的 `tools/headless.sh`，設 `NFVIEW_UI_LAYOUT=1` 與 `OMNIPLAY_NO_AUDIO=1`。
   - 用暫時的 `HOME` 與 4 個 XDG 變數。
   - 5 部測試片各 1 次：搜尋完整片名，開詳細頁，截圖。再按 `→`、`Tab` 各 1 次，各截圖 1 張。
   - 腳本：`2:key=enter;4:key=slash;5:text=<片名>;7:key=enter;8:key=enter;10:shot;11:key=right;12:shot;13:key=tab;14:shot;15:key=q`。
   - 另跑 1 次：89203 在詳細頁按 `Enter` 播放。
8. 用 `tools/regress.sh` 比較新執行檔與前次結果（DEF-BROWSE-SIGTERM 合併後）。

只用假資料。platform 沒有送服務的請求。

## 結果

第 7 步（`[ui] layout details` 行與截圖）：

| 測試片 | 播放鍵 | 進度 | 第 1、2 行 | 右欄 | `→` 後 | `Tab` 後 |
|---|---|---|---|---|---|---|
| 89201 電影 沒有進度 | 「播放」 | `progress=-` | `line1=text,text`（2026、1 小時 30 分鐘），`line2=badge` | `right=-` | `focus=mylist` | `focus=play` |
| 89202 電影 有進度 | 「接續播放」 | `0.333:30 分鐘/90 分鐘` | `line1=text,text,badge`（加高畫質），`line2=badge,text`（虛構的分級原因） | 演員、類型、電影性質 | `focus=mylist` | `focus=play` |
| 89203 影集 2 季 | 「接續播放 第 1 季第 3 集」 | `progress=-` | `line1=text`，`line2=badge` | `right=-` | `season index=1 number=2`，焦點不動 | `focus=mylist` |
| 89204 影集 1 季 | 播放鍵寬 190 | `progress=-` | `line1=text`，`line2=badge` | `right=-` | `focus=mylist` | `focus=play` |
| 89205 影集 目前這一集 | 「接續播放 第 2 季第 2 集」 | `0.111:5 分鐘/45 分鐘` | `line1=text,text,badge`（2026、迷你影集、高畫質），`line2=badge,text` | 演員、類型、節目性質 | 換季，焦點不動 | `focus=mylist` |

- 假資料：89202 的 bookmark 1800 秒、長度 5400 秒，比例 0.333。89205 的目前這一集 bookmark 300 秒、長度 2700 秒，比例 0.111。
- 89203 按 `Enter`：`play request id=89203103 title=89203`，是第 1 季第 3 集。
- 截圖都沒有鈴鐺與靜音鍵。進度條是中性色。
- 季：89203、89205 是 `season=menu`，89204 是 `season=name`。集清單的標題是「集數」。
- 影集開詳細頁時，卡片快取沒有這部片，所以送 1 次 `card current request why=details ids=1`。請求種類不變（`Job::Current`）。

| 驗收條件 | 指令或步驟 | 結果 |
|---|---|---|
| REQ-UX-011 | 第 7 步 | 3 種文字都和驗收條件相同。播放的集 id 是第 3 集 |
| REQ-UX-077 (1)(2) | 第 7 步 | 分鐘數和比例都和假資料相同 |
| REQ-UX-077 (3) | 第 7 步 | 89201、89203 沒有進度條。播放鍵都在 y=256。沒有進度條時，片名往下移到播放鍵上方，截圖沒有空位 |
| REQ-UX-077 (4) | 單元測試 `details_progress_fixtures` | ok |
| REQ-UX-078 (1)～(3) | 第 7 步 | 見上表 |
| REQ-UX-078 (3b) | 單元測試 `info_and_right_lines`、`progress_text` | ok。假資料沒有 101 分鐘與 45 分鐘的電影，platform 只看到 90 分鐘的「1 小時 30 分鐘」 |
| REQ-UX-079 (1)～(3) | 第 7 步，單元測試 `button_row` | 播放鍵與加入清單，沒有空位。評分的順序與左移由單元測試驗 |
| REQ-UX-079 (4) | 第 7 步，單元測試 `button_row_keys` | 電影與 1 季：`→` 移到加入清單。2 季：`→` 換季，`Tab` 移到加入清單 |
| build、test、clippy | `tools/issue.py merge 380`（platform-merge） | 都通過。passed 954，failed 0，ignored 4（前次 949）。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-380.log` |
| PR 的 Actions | `gh pr checks 380` | `linux` pass（3m16s），`windows` pass（1m18s） |
| regress | 第 8 步 | `summary pass=16 diff=0`，`load_max` 是 32.68，`lowload=1` |
| 合併與 push | 同上 | `MERGED PR #380 (UX-DETAIL-FILL) as 9c9e0fb7; pushed main`。作者都是 `wusung` |
| 執行檔大小 | `stat` | 前次 31354960 bytes，改後 31454152 bytes |

## 其他

- 89205 左欄的目前集寫成「第 2 季第 2 集：第 2 集：細節 2-2」。假資料的集名本身有「第 2 集：」字首，所以重複了。Netflix 的集名格式要由 qa 確認。
- 圖片區仍有按鍵提示（例如「Tab：換按鈕　Enter：播放　Esc：關閉」）。REQ-UX-083 要拿掉，但不在本任務範圍。
- 分級原因、種類文字、畫質在 Netflix 上是空值，要等 NF-OBS-NEXT 第 36、37 項的觀察。REQ-UX-078 (6) 由 qa 用租約確認。
- design-193 的 worktree 已刪除（分支保留）。
