# 測試報告：UX-MYLIST

- **Issue／PR：** issue #326，PR #328（head `8533521`）
- **Review：** PASS（issue #326 lead 留言）
- **合併 commit：** `88fc8917`（`tools/issue.py merge 328`）
- **版號線：** v0.5.0
- **日期：** 2026-12-17

## 改動檔案（合併 commit 相對 main）

```
 docs/usage.md         |  47 ++++-
 src/browse.rs         | 243 +++++++++++++++++++++++---
 src/browse_details.rs |  99 +++++++++--
 src/browse_home.rs    | 467 ++++++++++++++++++++++++++++++++++++++++++++++++--
 src/service.rs        |  25 +++
 src/theme.rs          |   7 +
```

詳細頁與展開卡片加上「我的清單」按鈕，可以加入與移除。只有 Netflix 假資料支援，清單狀態只放在記憶體。真實的 Netflix 與 Disney+ 目錄不顯示按鈕，也不送請求。

## 檢查程序

1. 合併前確認 PR head 是 `8533521`，分支的基底是新歷史（`c895a66` 是它的祖先）。`git merge-tree` 對 main 沒有衝突。PR 的 Actions（`linux`、`windows`）都通過。
2. 合併前確認 `git log origin/main..main` 的作者都是 `wusung`。
3. 合併經 `tools/lowload.sh --max 99 --hold 1` 取得 `nfperf.lock` 後執行，再執行 `tools/issue.py merge 328`。
4. 從 `../wt/platform-merge` 複製執行檔。它的 `src`、`tests`、`Cargo.*` 和合併 commit 相同。
5. 用新執行檔執行 `browse --fake tests/fixtures/browse` 4 次。指令都加主 tree 的 `tools/headless.sh`，設 `NFVIEW_UI_LAYOUT=1` 與 `OMNIPLAY_NO_AUDIO=1`，用暫時的 `HOME` 與 4 個 XDG 變數。按鈕只用按鍵操作。每次執行由 `timeout` 結束（結束碼 124），結束後列出暫時目錄的檔案：
   - d（詳細頁）：`2:key=enter;3.5:key=down;3.7:key=right;3.9:key=right;4.3:key=enter;5.7:key=tab;6.2:key=enter;8.2:key=escape;11:key=enter;12.2:key=tab;12.4:key=enter`，另加 4 次截圖。
   - c（展開卡片）：`2:key=enter;5.5:hover=853,570;6.8:key=tab;7:key=tab;7.4:key=enter;10:key=enter`，另加 3 次截圖。
   - e（「兒童」設定檔，清單原本是空的）：`2:key=right;2.2:key=right;2.6:key=enter;4.5:key=enter;5.5:key=tab;5.8:key=enter;7:key=escape;8:key=down;8.4:key=down`，另加 1 次截圖。
   - n（和 d 相同的操作，但沒有清單操作）：`2:key=enter;3.5:key=down;3.7:key=right;3.9:key=right;4.3:key=enter;8.2:key=escape`。
6. 用 `tools/regress.sh` 比較新執行檔與前次結果（PLAY-BUFFER-BAR 合併後）。

只用假資料與 Sintel。platform 沒有送服務的請求。

## 結果

| 驗收條件 | 指令或步驟 | 結果 |
|---|---|---|
| 1. 詳細頁加入 | d | `t=6.200 list send id=81021 add=true via=details`，`t=6.702 list done ... in_list=true ms=501`，`list row ... op=insert row=7 items=27`。按鈕從 `add` 變成 `remove` |
| 1. 詳細頁移除 | d | `t=12.401 list send id=81021 add=false`，`t=12.901 list done ... in_list=false ms=500`，`op=remove row=7 items=26`。按鈕變回 `add` |
| 1. 卡片加入 | c | `t=7.400 list send id=81065 add=true via=card`，`t=7.902 list done ... ms=501`，`op=insert row=7 items=27`。按鈕從 `add` 變成 `remove`，卡片沒有收回 |
| 1. 卡片移除 | c | 同一張卡片再按 `Enter`：`t=10.000 list send id=81065 add=false via=card`，`t=10.501 list done ... ms=500`，`op=remove row=7 items=26`。按鈕變回 `add` |
| 2. 截圖與按鍵 | d、c | `d3.png`：詳細頁的按鈕是「播放」與「移除」，「移除」有淺灰色焦點框，提示「Tab：換按鈕　Enter：移除　Esc：關閉」。`c2.png`：卡片的我的清單按鈕是勾，有焦點圈。按鈕只用中性色，沒有服務名稱與品牌色。所有操作都用 `key=tab` 與 `key=enter` |
| 3. 清單原本是空的 | e | `t=6.302 list row ... id=82100 op=add row=2 items=1`。截圖 `e2.png`：首頁第 3 排出現「我的清單」，計數 `#2 1/1` |
| 4. 不支援的服務 | 單元測試與 c | `list_unsupported_no_button` 與 `list_row_comes_and_goes` 都是 ok。c 的第 1 次試跑展開了 Disney+ 假資料的卡片，log 是 `mylist card id=entity-... button=none`，卡片只有播放與更多資訊 2 個按鈕 |
| 5. 不寫檔 | 比較 d 與 n 的檔案清單 | 只差 3 個 `cache/mesa_shader_cache/` 的檔（GPU 驅動的快取）。`config/` 都只有 `omniplay/fake/services.json` 與 `pulse/cookie`。c、e 和 n 的差別只有 mesa 快取、海報快取與 `home.json` 的設定檔目錄名稱。沒有清單狀態的檔 |
| 6. build、test、clippy | `tools/issue.py merge 328`（platform-merge） | 都通過。lib 796 passed，4 ignored，0 failed（前次 789，多 7 個新測試）。`omniplay` 執行檔 24 passed。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-328.log` |
| 6. regress | `tools/regress.sh --bin <新> --base <前次>` | `summary pass=16 diff=0`。`load_max` 是 43.53 |
| 6. PR 的 Actions | `gh pr checks 328` | `linux` pass（3m3s），`windows` pass（1m30s） |
| 合併與 push | 同條件 6 | `MERGED PR #328 (UX-MYLIST) as 88fc8917; pushed main`。作者都是 `wusung` |
| 執行檔大小 | `ls -l` | 前次 31011632 bytes，改後 31067904 bytes，多 56272 bytes |

截圖在 platform 的 scratchpad：`d2.png`、`d3.png`、`d4.png`、`row.png`、`c1.png`、`c2.png`、`c3.png`、`e2.png`。

## 其他

- PR 在「我的清單」排展開同一部片，從那張卡片移除。platform 改成在同一張卡片上再按 1 次 `Enter`。
- PR 提出 2 項 Scope 以外的事，交 lead 判斷：
  - 設 `NFVIEW_INJECT_NET_DELAY` 或 `NFVIEW_FAKE_AUTH_EXPIRED` 時，按鈕不顯示。
  - Netflix 的清單寫入另開任務。
- swe-170 的 scratchpad 沒有 `target/` 與執行檔，不用清理。
