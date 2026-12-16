# 測試報告：DEF-SUB-MENU-CLOSE-POS

- **Issue／PR：** issue #269，PR #272（head `5062050`）
- **Review：** PASS（issue #269 lead 留言）
- **合併 commit：** `c1254f4`（`tools/issue.py merge 272`）
- **版號線：** v0.5.0
- **日期：** 2026-12-17

## 改動檔案（合併 commit 相對 main）

```
 src/player_menu.rs | 96 ++++++++++++++++++++++++++++++++++++++++--------------
```

字幕面板的「關閉」改成捲動清單的第 1 項，跟著清單捲動。

## 檢查程序

1. 合併前確認 PR head 是 `5062050`。`git merge-tree` 對 main 沒有衝突。
2. 合併經 `tools/lowload.sh --max 99 --hold 1` 取得 `nfperf.lock` 後執行（等待 2 s），再執行 `tools/issue.py merge 272`。
3. 從 `../wt/platform-merge` 複製執行檔。它的 `src` 和合併 commit 相同。
4. 照 PR #272 驗收 1、2 在 1280x720 視窗執行 `test-play 30`。字幕用 Sintel 的 10 個加 `tests/fixtures/subs-40/` 的 40 個。用主 tree 的 `tools/headless.sh`，暫時的 `HOME` 與 `XDG_*`，`OMNIPLAY_NO_AUDIO=1`。
5. 腳本只用 `NFVIEW_UI_SCRIPT`，方向鍵每 0.12 秒 1 次：
   1. `sub=off`，`key=a`，`arrowdown` 50 次，`enter`。
   2. `key=a`，`arrowup` 55 次，`enter`。
   3. `key=a`，`wheel=1080,400,-3000`。
6. 用 `tools/regress.sh` 比較新執行檔與前次結果（Y-BGPROTO 合併後）。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| build、test、clippy | `tools/issue.py merge 272`（platform-merge） | 都通過。lib 699 passed，4 ignored，0 failed（前次 697）。`omniplay` 執行檔 23 passed。log `docs/test-reports/.merge-PR-272.log` |
| 合併與 push | 同上 | `MERGED PR #272 (DEF-SUB-MENU-CLOSE-POS) as c1254f4; pushed main` |
| 開面板 | `key=a` | 「關閉」是清單第 1 項，打勾並反白 |
| 往下到最後 1 個字幕 | `arrowdown` 50 次 | 清單捲到底，`zh-Hant` 反白。「關閉」捲出畫面，標題下方第 1 列是 `lv`。`enter` 後 `t=11.501 subtitles=zh-Hant via=menu-key` |
| 往上回到「關閉」 | `arrowup` 55 次 | 清單回到最上方，「關閉」反白。`enter` 後 `t=22.504 subtitles=關閉 via=menu-key` |
| 滾輪 | `wheel=1080,400,-3000` | 清單捲到最下方，`zh-Hant` 完整可見，右邊有捲動條。「關閉」不在畫面內 |
| 「台灣用語」開關 | 上面 4 張截圖 | 都固定在清單下方 |
| log | 同上 | 結束碼 0。`panic` 0 行。腳本沒有 `bad item` |
| regress | `tools/regress.sh --bin <新> --base <前次>` | `summary pass=16 diff=0`。`load_max` 是 30.86 |
| 執行檔大小 | `ls -l` | 前次 30734440 bytes，改後 30734120 bytes，少 320 bytes |

## 沒有驗證的項目

- 全螢幕 1920x1080：只跑 1280x720。全螢幕以 PR #272 的結果為準。
- 服務的字幕清單：由 qa 用真實帳號實測。
