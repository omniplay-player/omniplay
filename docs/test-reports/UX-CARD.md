# 測試報告：UX-CARD

- **Issue／PR：** issue #298，PR #300（head `f4a6b3e`）
- **Review：** PASS（issue #298 lead 留言）
- **合併 commit：** `ffabd34`（`tools/issue.py merge 300`）
- **版號線：** v0.5.0
- **日期：** 2026-12-17

## 改動檔案（合併 commit 相對 main）

```
 docs/catalog/api.md                       |  28 ++
 docs/usage.md                             |  40 ++-
 src/bin/omniplay/commands/browse.rs       |   3 +
 src/browse.rs                             | 519 ++++++++++++++++++++++++++++--
 src/browse_details.rs                     |  18 +-
 src/browse_home.rs                        | 331 ++++++++++++++++++-
 src/catalog.rs                            | 108 +++++++
 src/netdelay.rs                           |  22 ++
 src/service.rs                            |  12 +
 tests/fixtures/browse/gen-ux-card.py      |  81 +++++
 tests/fixtures/browse/gen.py              |   4 +-
 tests/fixtures/browse/home-ux.json        |  17 +
 tests/fixtures/browse/home.json           |   4 +-
 tests/fixtures/browse/titles-ux-card.json | 185 +++++++++++
```

選片畫面的卡片改成 16:9，右邊露出下一張的 0.3。滑鼠停 0.4 秒展開卡片，有播放、我的清單、詳細資料鈕與進度條。影集的目前集用 Falcor `current` 讀取，依 id 快取。滑鼠指到可以點的元件時顯示手形。排的數量只在 `NFVIEW_UI_LAYOUT=1` 時畫。

## 檢查程序

1. 合併前確認 PR head 是 `f4a6b3e`。`git merge-tree` 對 main 沒有衝突。
2. 合併經 `tools/lowload.sh --max 99 --hold 1` 取得 `nfperf.lock` 後執行（等待 1 s），再執行 `tools/issue.py merge 300`。
3. 從 `../wt/platform-merge` 複製執行檔。它的 `src`、`tests`、`Cargo.*` 和合併 commit 相同。
4. 照 PR #300 的驗收步驟，用 swe log 中的腳本行重建 `NFVIEW_UI_SCRIPT`，用新執行檔再跑 1 次。指令是 `tools/headless.sh <新> browse --fake tests/fixtures/browse`。用主 tree 的 `tools/headless.sh`，暫時的 `HOME` 與 `XDG_*`，`OMNIPLAY_NO_AUDIO=1`，`NFVIEW_UI_LAYOUT=1`（b7 不設）。
5. b8 的失敗注入：複製 `tests/fixtures/browse` 到暫存目錄，`config.json` 設 `delay_ms` 500、`fail` 為 `current` 0 到 600 s。
6. 用 `tools/regress.sh` 比較新執行檔與前次結果（DEF-NEXT-START-POS 合併後）。

platform 沒有送 Netflix 或 Disney+ 的請求。截圖只用假資料與 Sintel。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| build、test、clippy | `tools/issue.py merge 300`（platform-merge） | 都通過。lib 754 passed，4 ignored，0 failed（前次 742）。`omniplay` 執行檔 23 passed。log `docs/test-reports/.merge-PR-300.log` |
| 合併與 push | 同上 | `MERGED PR #300 (UX-CARD) as ffabd34; pushed main` |
| a1 版面（REQ-UX-063、066） | 開首頁後截圖 | `tile=224.2x126.1 ratio=1.778 cols=5 peek=0.30`。排右上有數量 |
| b7 沒有排數量、卡片播放鈕 | 不設 `NFVIEW_UI_LAYOUT`，滑鼠停在卡片後點播放鈕 | 截圖沒有排數量，沒有 `layout home` 行。`card play id=81034`，`playing id=95034003 title=81034 start_ms=1120` |
| b1 展開卡片與游標（REQ-UX-004、065） | 滑鼠停在「繼續觀看」第 2、第 1 張卡片 | `cursor pointer`，`card open full row=0 col=1 id=81145 ms=702 progress=true`，`card close ... via=leave`，`cursor default`。第 1 欄的卡片 `card=0,411,336,309`，在畫面左緣內 |
| b3 鍵盤焦點 | 右鍵 5 次、下鍵 8 次 | `card open` 0 行 |
| b4 影集卡片（REQ-UX-006） | 「卡片測試」排 | 89303 第 1 次 `card current request ... why=card ids=1`，第 2 次展開 `progress=true episode=true`，沒有再送請求。截圖顯示「第 1 季第 3 集：卡片測試 1-3」與「27 分鐘/64 分鐘」。電影 89301 `progress=true`，沒有進度的 89304 `progress=false` |
| b6 「繼續觀看」第 2 頁 | 右鍵 24 次，滑鼠停在 89302，點卡片 | `card current request ... why=row ids=2`，`ready ... found=1`。`card open full ... id=89302 progress=true episode=true`，沒有再送請求。點卡片後 `page=details open id=89302` |
| b8 `current` 失敗 | 失敗注入的假資料 | `card current failed ... ids=2` 與 `ids=1`，log 沒有片名。卡片照樣展開，`progress=false episode=false` |
| b10 其他畫面的游標 | 詳細資料、設定檔畫面 | `cursor pointer` 與 `cursor default` 交替 5 次 |
| log | 8 次執行 | 結束碼都是 0。`panic` 0 行 |
| 改後截圖 | — | 卡片與鈕只有中性灰色與幾何圖形，沒有服務的標誌與品牌配色，沒有角標 |
| regress 第 1 次 | `tools/regress.sh --bin <新> --base <前次>` | `summary pass=15 diff=1`。DIFF 是 `play.dropped_pct`（前次 0.00，這次 0.69）。`load_max` 是 62.89 |
| regress 第 2 次 | 依決定 79 重跑 1 次 | `summary pass=16 diff=0`。`load_max` 是 52.80 |
| 執行檔大小 | `ls -l` | 前次 30852976 bytes，改後 30927504 bytes，多 74528 bytes |

截圖在 `/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/7e64df26-8465-459b-8a7d-5a8c44c1a9da/scratchpad/m300/out/`（暫存）。swe 的截圖與 log 在 `/home/foxdie/Projects/netflix-linux-poc/wt/UX-CARD-swe-157/evidence/`，worktree 刪除後保留。

## 沒有驗證的項目

- 驗收 5：Netflix 帳號實測。`current` 的 `summary.episode`、`summary.season`、`runtime`、`bookmarkPosition` 沒有真實回應可以對照（PR #300 註明）。由 qa 申請 Netflix 租約後實測。
