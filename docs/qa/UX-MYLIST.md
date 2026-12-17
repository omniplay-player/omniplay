# qa 報告：UX-MYLIST

- **Issue：** #326（PR #328）
- **合併 commit：** `88fc8917`。執行檔：用 `git archive` 取出後 build，大小 31067904 bytes，和 platform 的報告相同。
- **日期：** 2026-12-17
- **方式：** REQ-UX-007 用假資料實測，詳細頁與展開卡片各 1 次，加上清單原本是空的情況（lead 在 #326 的留言）。指令是 `browse --fake tests/fixtures/browse`，加主 tree 的 `tools/headless.sh`。每次用新的暫時 `HOME` 與 4 個 XDG 變數。設 `OMNIPLAY_NO_AUDIO=1` 與 `NFVIEW_UI_LAYOUT=1`。只用按鍵操作，沒有點按鈕。截圖只在 qa scratchpad，判讀後刪除。
- **不在本報告：** 真實帳號的選做項目，等 Netflix 寫入的任務。

## 結果：PASS

| 項目 | 腳本 | log | 截圖 |
|---|---|---|---|
| 詳細頁加入 | 設定檔 #1，下、右、右、`Enter` 開 81021 的詳細頁，`Tab`、`Enter` | `t=6.201 list send id=81021 add=true via=details`，`t=6.702 list done ... in_list=true ms=501`，`list row ... op=insert row=7 items=27`。按鈕 `add` → `busy` → `remove` | 按鈕從「加入我的清單」變成「移除」，提示「Enter：移除」 |
| 詳細頁移除 | `Esc` 關閉，再開同一部，`Tab`、`Enter` | 重新開啟時是 `button=remove`。`t=12.401 list send ... add=false`，`t=12.903 list done ... in_list=false ms=502`，`op=remove row=7 items=26` | — |
| 卡片加入 | 滑鼠停在 81065 展開卡片，`Tab` 2 次、`Enter` | `t=7.400 list send id=81065 add=true via=card`，`t=7.903 list done ... ms=502`，`op=insert row=7 items=27`。`button=remove focus=mylist` | 卡片的我的清單按鈕是勾，有淺色焦點圈，卡片沒有收回 |
| 卡片移除 | 同一張卡片再按 `Enter` | `t=10.001 list send id=81065 add=false via=card`，`t=10.503 list done ... ms=501`，`op=remove row=7 items=26`。`button=add` | — |
| 清單原本是空的 | 設定檔 #3（兒童），開 82100 的詳細頁，`Tab`、`Enter`，`Esc`，下 2 次 | `t=5.802 list send id=82100 add=true`，`t=6.303 list done ... ms=501`，`list row ... op=add row=2 items=1` | 首頁第 3 排是「我的清單」，計數 `#2 1/1`，有這 1 部片 |
| 播放鍵的預設焦點框 | 開詳細頁後不按鍵 | `mylist details id=81021 button=add focus=play` | 「播放」有淺色焦點框，「加入我的清單」沒有。提示「Tab：換按鈕　Enter：播放」 |
| 不寫檔 | 同樣的導覽、不操作清單的對照執行（n） | 加入與移除的 2 次執行（d、c）和 n 的檔案清單相同（不含 GPU 驅動快取與海報）。e 只差 `home.json` 的設定檔目錄名稱。沒有清單狀態的檔 | — |
| log | 5 次執行 | 結束碼都是 0，`panic` 0 行 | — |

- 從 `list send` 到排更新（`list row`）都是約 0.50 秒（501～502 ms），在 2 秒內。
- 按鈕只用中性色，沒有服務的名稱與品牌色。
- Disney+ 與 Netflix 真實目錄沒有按鈕（驗收 4），引用 platform 報告的單元測試與 Disney+ 假資料卡片的 log，qa 沒有重做。

## 原始資料

- qa scratchpad 的 `myl/run.sh` 與各次的 log、檔案清單（本機，沒有 commit）。
