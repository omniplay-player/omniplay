# 測試報告：DEF-SCRIPT-TAP-REPAINT

- **Issue／PR：** issue #273，PR #276（head `f83f9b7`）
- **Review：** PASS（issue #273 lead 留言）
- **合併 commit：** `aa4b8fc`（`tools/issue.py merge 276`）
- **版號線：** v0.5.0
- **日期：** 2026-12-17

## 改動檔案（合併 commit 相對 main）

```
 src/ui.rs | 23 +++++++++++++++++++----
```

播放視窗的 UI 腳本把 `move`、`tap`、`drag`、`wheel` 放進佇列後，要求重畫。暫停時腳本的 `tap=` 不再停在佇列中。

## 檢查程序

1. 合併前確認 PR head 是 `f83f9b7`。`git merge-tree` 對 main 沒有衝突。
2. 合併經 `tools/lowload.sh --max 99 --hold 1` 取得 `nfperf.lock` 後執行（等待 1 s），再執行 `tools/issue.py merge 276`。
3. 從 `../wt/platform-merge` 複製執行檔。它的 `src` 和合併 commit 相同。
4. 照 PR #276 的情況 A、C 執行 `test-play 20`（Sintel）。用主 tree 的 `tools/headless.sh`，暫時的 `HOME` 與 `XDG_*`，`OMNIPLAY_NO_AUDIO=1`。前次執行檔（DEF-RELOGIN-Q 合併後）與新執行檔跑同一個腳本：
   - A：`5:tap=400,250;7:tap=400,250;10:key=q`，每個執行檔 3 次。
   - C：`5:tap=400,250;7:key=space;10:key=q`，每個執行檔 1 次。
5. 用 `tools/regress.sh` 比較新執行檔與前次結果。

## 結果

| 項目 | 腳本的步驟 | 結果 |
|---|---|---|
| build、test、clippy | `tools/issue.py merge 276`（platform-merge） | 都通過。lib 710 passed，4 ignored，0 failed（和前次相同）。`omniplay` 執行檔 23 passed。log `docs/test-reports/.merge-PR-276.log` |
| 合併與 push | 同上 | `MERGED PR #276 (DEF-SCRIPT-TAP-REPAINT) as aa4b8fc; pushed main` |
| A，前次執行檔 | 3 次 | `pause via=click` 在 t=5.224、5.244、5.229。7 秒的 `tap=` 3 次都沒有 `play via=click`，下一行是 t=10.000 的 `key=q` |
| A，新執行檔 | 3 次 | `pause via=click` 在 t=5.231、5.222、5.229。`play via=click` 在 t=7.214、7.219、7.228，都在 7.0 到 7.5 秒之間 |
| C，2 個執行檔 | 1 次 | 前次 `t=5.222 pause via=click`，`t=7.000 play via=space`。新的 `t=5.218 pause via=click`，`t=7.000 play via=space`。結果相同 |
| log | 8 次執行 | 結束碼都是 0。`panic` 0 行 |
| regress | `tools/regress.sh --bin <新> --base <前次>` | `summary pass=16 diff=0`。`load_max` 是 11.72 |
| 執行檔大小 | `ls -l` | 前次 30721736 bytes，改後 30721320 bytes，少 416 bytes |

## 沒有驗證的項目

- `drag=`、`wheel=`、`move=` 在暫停時的行為：只用 `tap=` 驗證。這 3 個用同一個寫法，見 PR #276。
- 選片畫面（`browse`）的 `tap=`：這次沒有改動。
