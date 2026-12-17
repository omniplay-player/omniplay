# 測試報告：TD-UI-THEME

- **Issue／PR：** issue #303，PR #308（head `c17bfa5`）
- **Review：** PASS（issue #303 lead 留言）
- **合併 commit：** `b7584e5`（`tools/issue.py merge 308`）
- **版號線：** v0.5.0
- **日期：** 2026-12-17

## 改動檔案（合併 commit 相對 main）

```
 17 files changed, 1187 insertions(+), 340 deletions(-)
```

- 新增 `src/theme.rs`：每個畫面 1 個子模組，各分顏色、字級、間距、圓角、尺寸 5 組。數值不變。
- 各畫面檔改用 `theme` 的常數（`browse*.rs`、`player_*.rs`、`ui.rs`、`subs_render.rs` 等 12 個檔）。
- `theme::window_size()` 讀 `OMNIPLAY_WINDOW_SIZE=<寬>x<高>`。第 1 格畫面印 `[ui] window inner=<寬>x<高> ppp=<值>`。
- 新增設計文件 `docs/design/TD-UI-THEME.md`。`docs/usage.md` 加 1 行。

## 檢查程序

1. 合併前確認 PR head 是 `c17bfa5`。`git merge-tree` 對 main 沒有衝突。
2. 合併經 `tools/lowload.sh --max 99 --hold 1` 取得 `nfperf.lock` 後執行（等待 1 s），再執行 `tools/issue.py merge 308`。
3. 從 `../wt/platform-merge` 複製執行檔。它的 `src`、`tests`、`Cargo.*` 和合併 commit 相同。
4. 在主 tree 照驗收 2 執行 `rg`。
5. 照驗收 3 設 `OMNIPLAY_WINDOW_SIZE` 執行 `browse --fake` 與 `test-play`。
6. 照驗收 4，前次執行檔（UX-NAV-MY 合併後）與新執行檔跑 PR #308 的同一組腳本，用 `magick compare -metric AE` 逐像素比較。browse 用 `--fake tests/fixtures/browse`，test-play 播 Sintel。
7. 用 `tools/regress.sh` 比較新執行檔與前次結果。

所有視窗都用主 tree 的 `tools/headless.sh`，暫時的 `HOME` 與 `XDG_*`。platform 沒有送 Netflix 或 Disney+ 的請求。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| build、test、clippy | `tools/issue.py merge 308`（platform-merge） | 都通過。lib 767 passed，4 ignored，0 failed（前次 766）。`omniplay` 執行檔 23 passed。log `docs/test-reports/.merge-PR-308.log` |
| 合併與 push | 同上 | `MERGED PR #308 (TD-UI-THEME) as b7584e5; pushed main` |
| 驗收 2：顏色常數 | `rg -n 'Color32::from_' src --glob '!theme.rs'` | 0 行，exit 1 |
| 驗收 3：`1248x591` | `browse --fake` | `[ui] window inner=1248x591 ppp=1`，截圖 1248x591 |
| 驗收 3：`1888x951` | `browse --fake` | `[ui] window inner=1888x951 ppp=1`，截圖 1888x951 |
| 驗收 3：`abc` | `browse --fake` | `[ui] window size: invalid abc`，`window inner=1280x720` |
| 驗收 3：`test-play` | `1248x591` | `[ui] window inner=1248x591 ppp=1` |
| 驗收 4：browse | 設定檔、PIN、首頁、詳細頁、集清單、展開卡片 6 張 | AE 都是 0 |
| 驗收 4：test-play | 音軌與字幕面板、全螢幕控制列 | AE 都是 0 |
| 驗收 4：播放控制列 | `bar.png` | 整張 AE 247200。只在影片區（y 87～632）。上方黑邊（y 0～87）與控制列（y 640～720）AE 0 |
| `theme::tests::window_size_parse` | 合併的 log | ok |
| log | 所有執行 | 結束碼都是 0。`panic` 0 行 |
| regress | `tools/regress.sh --bin <新> --base <前次>` | `summary pass=16 diff=0`。`load_max` 是 50.45 |
| 執行檔大小 | `ls -l` | 前次 30954432 bytes，改後 30955584 bytes，多 1152 bytes |

- `bar.png` 的差異在跳到 60 s 後的影片畫面。跳轉後先播低解析度的分段，2 個執行檔在截圖時間顯示的畫面不同。控制列的像素相同。

## 其他

- design-3 的 scratchpad 有 `target-new/`（2.2 GB）與 2 個執行檔。platform 已刪除。
