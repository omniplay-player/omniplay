# 測試報告：UX-WINDRAG

- **Issue／PR：** issue #244，PR #249（head `8aa6f14`）
- **Review：** PASS（issue #244 lead 留言）
- **合併 commit：** `c65a414`（`tools/issue.py merge 249`）
- **版號線：** v0.5.0
- **日期：** 2026-12-17

## 改動檔案（合併 commit 相對 main）

```
 docs/usage.md |  17 +++
 src/ui.rs     | 475 ++++++++++++++++++++++++++++++++++++++++++++++++++++++----
```

## 檢查程序

1. 合併前確認 PR head 是 `8aa6f14`。`git merge-tree` 對 main 沒有衝突。
2. 合併經 `tools/lowload.sh --max 99 --hold 1` 取得 `nfperf.lock` 後執行（等待 11 s），再執行 `tools/issue.py merge 249`。
3. 實測的執行檔：TD-NF-FINISH-WAIT（`f2da043`）緊接著合併，platform-merge 已重新 build。實測用 `f2da043` 的執行檔，它包含本任務。2 個任務改的檔案沒有重疊。
4. 用主 tree 的 `tools/headless.sh` 跑 PR #249 驗收 2 的腳本。Wayland 與 X11（`NF_HEADLESS_X11=1`）各跑視窗模式與全螢幕。暫時的 `HOME` 與 `XDG_*`，`OMNIPLAY_NO_AUDIO=1`。
5. 用 `tools/regress.sh` 比較新執行檔與 UX-NAV-DSN 之後的結果。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build、test、clippy | `tools/issue.py merge 249`（platform-merge） | 都通過。lib 650 passed，4 ignored，0 failed。`omniplay` 執行檔 20 passed。log `docs/test-reports/.merge-PR-249.log` |
| 合併與 push | 同上 | `MERGED PR #249 (UX-WINDRAG) as c65a414; pushed main` |
| 視窗模式拖動 | `4:drag=400,200,100,0;8:tap=400,200;10:key=space` | Wayland 與 X11 都有 `window drag start`。拖動後沒有暫停。之後點一下才暫停（`pause via=click`），`key=space` 恢復 |
| 全螢幕不拖動 | `2:key=f;6:drag=400,200,100,0;10:tap=400,200;12:key=space` | Wayland 與 X11 都沒有 `window drag start`。點一下暫停，`key=space` 恢復 |
| log | 4 次 `test-play 30` | 結束碼都是 0。`panic` 0 行 |
| regress | `tools/regress.sh --bin <新> --base <前次>` | `summary pass=16 diff=0`。`load_max` 是 16.74 |
| 執行檔大小 | `ls -l` | UX-NAV-DSN 合併後 30546016 bytes，本任務與 TD-NF-FINISH-WAIT 合併後 30574856 bytes |

## 沒有驗證的項目

- 真實桌面的拖動：無頭 KWin 只能確認程式送出拖動要求（`window drag start`）。視窗實際有沒有移動，要使用者在 Wayland 桌面確認。
