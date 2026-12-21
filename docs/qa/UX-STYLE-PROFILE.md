# qa 報告：UX-STYLE-PROFILE

- **Issue：** #332（PR #335）
- **合併 commit：** `aa8dffa7`（0.6.0）。執行檔：用 `git archive` 取出後 build，大小 31155320 bytes，和 platform 的報告相同。
- **日期：** 2026-12-18 00:00
- **方式：** REQ-STY-009 驗收 (1)～(4)，加上 lead 在 #332 改過的驗收 3（只用按鍵）。指令是 `browse --fake`，加主 tree 的 `tools/headless.sh`。假資料取自 `aa8dffa7` 的 `tests/fixtures/browse`：
  - 3 個設定檔：複製到暫時目錄，執行 `jq '.profiles |= .[0:3]' profiles.json`。
  - 4 個設定檔：原本的假資料。
- **執行環境：** 每次執行用新的暫時 `HOME` 與 4 個 `XDG_*`。設 `OMNIPLAY_NO_AUDIO=1` 與 `NFVIEW_UI_LAYOUT=1`。負載 load1 是 11.48。只用假資料，沒有送服務的請求。截圖只在 qa scratchpad，判讀後刪除。

| 執行 | 視窗 | 假資料 | 腳本 |
|---|---|---|---|
| n3 | 913x901 | 3 個設定檔 | `3:shot`，`4:hover=456,480`，`5:shot`，`7:key=enter`，`10:key=q` |
| k3 | 913x901 | 3 個設定檔 | `3:shot`，`4:key=right`，`5:shot`，`6:key=enter`，`10:key=p`，`12:shot`，`13:key=left`，`14:shot`，`15:hover=456,598`，`16:shot`，`17:key=escape`，`19:key=q` |
| w3 | 1888x951 | 3 個設定檔 | `3:shot`，`4:key=enter`，`7:key=q` |
| f4 | 913x901 | 4 個設定檔 | `3:shot`，`4:key=enter`，`7:key=q` |

## 結果：PASS

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| (1) 背景 | PASS | `bg=rgba(0,0,0,1.00)`。9 張截圖的 (5,5) 都是 (0,0,0) |
| (1) 沒有紅色系的漸層 | PASS | 9 張截圖的紅色系像素（R − max(G, B) > 40）都是 0 |
| (2) 標題 | PASS | `title=352.2,363,208.6,38 font=32 weight=700 color=rgba(255,255,255,1.00)` |
| (2) 按鈕 | PASS | `btn=1 rect=304.5,417,96,125`，`btn=2 rect=408.5,...`，`btn=3 rect=512.5,...`，`radius=16 pad=12`。間距 408.5 − (304.5 + 96) = 8，log 有 `gap=8` |
| (2) 頭像 | PASS | `avatar=316.5,429,72,72 avatar_radius=12` |
| (2) 名稱 | PASS | `name=316.5,512,72,18 name_font=14`。一般狀態 `name_color=rgba(255,255,255,0.70)`。字重見附註 |
| (3) 滑鼠停在第 2 個按鈕 | PASS | n3：`btn=2 ... state=hover bg=rgba(255,255,255,0.10) ... name_color=rgba(255,255,255,1.00)`。截圖第 2 個按鈕有淺色的底，名稱變白 |
| (4) 左右空白 | PASS | 913x901：`group=304.5,417,304,125 margin_l=304.5 margin_r=304.5` |
| 1888x951 置中 | PASS | w3：`group=792,442,304,125 margin_l=792.0 margin_r=792.0`。按鈕、頭像、名稱的大小與圓角和 913x901 相同 |
| 4 個設定檔 | PASS | f4：`cols=4 rows=1 group=252.5,417,408,125 margin_l=252.5 margin_r=252.5 gap=8` |
| 驗收 3：焦點在第 1 個設定檔 | PASS | k3 開始時：`focus=1 ring=rgba(255,255,255,1.00) ring_w=2 ring_radius=16`。截圖第 1 個按鈕有白色框 |
| 驗收 3：焦點在第 2 個設定檔 | PASS | `key=right` 後：`t=4.000 profile service=netflix focus #2`，`focus=2 ring=rgba(255,255,255,1.00) ring_w=2 ring_radius=16`。截圖白色框移到第 2 個 |
| 驗收 3：切換選單 | PASS | `key=enter`：`t=6.501 ... switched #2`。`key=p`：`t=10.000 ... menu switch count=3`。截圖焦點在第 2 個（「使用中」），下方有「關閉（Esc）」。`key=left`：`t=13.000 ... focus #1` |
| 驗收 3：「關閉」 | PASS | 一般：`close=397,578,119.1,40 radius=20 pad=6,16 font=16 ... bg=rgba(0,0,0,0.70) state=normal`。滑鼠停留：`bg=rgba(255,255,255,0.10) state=hover`，截圖按鈕有淺灰色的底。按鈕在設定檔按鈕下方 36（578 − (417 + 125)） |
| 驗收 4：行為不變 | PASS | 方向鍵、`Enter`、`p`、`Esc` 的結果和以前相同。`Esc`：`t=17.000 ... menu closed; profile unchanged`。單元測試見 platform 報告：lib 814 passed，0 failed |
| 不寫真實設定 | PASS | 寫入的檔都在暫時目錄：`omniplay/fake/services.json`、`fake/catalog/.../home.json`、`pulse/cookie`、GPU 驅動快取 |
| log | PASS | 4 次執行結束碼都是 0，`panic` 0 行 |

- 名稱與「關閉」的字重：REQ-STY-009 寫 500，log 是 `name_weight=400` 與 `weight=400`。設計文件 `docs/design/UX-STYLE-PROFILE.md` 第 25、34 行寫明：介面字型沒有 500，用一般字重（400 比 700 接近）。設計文件已記錄這個差異，qa 不判定 FAIL。
- 數值和 platform 報告相同。
- 帳號實測：這個任務只改樣式，不需要。

## 原始資料

- qa scratchpad 的 `prof/run.sh` 與各次的 log（本機，沒有 commit）。截圖判讀後已刪除。

## v0.6.0-rc.1 重測

- **版本：** v0.6.0-rc.1（`ac350aa67`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `cfbbd0cc7c7c384a`）
- **判定：** PASS
- **日期：** 2026-12-21 10:32～10:33 CST
- **執行環境：** 每次執行用新的暫時 `HOME` 與 4 個 `XDG_*`。指令加主 tree 的 `tools/headless.sh`。設 `OMNIPLAY_NO_AUDIO=1`、`NFVIEW_UI_LAYOUT=1`、`timeout 90`。假資料是 `ac350aa67` 的 `tests/fixtures/browse`，複製後用 `jq '.profiles |= .[0:3]'` 留 3 個設定檔。視窗 913x901。負載 load1 約 20。log 沒有 http 請求。
- **重跑：** main 報告的 n3 與 k3 腳本，各 1 次。w3、f4 引用 main 的結果（PASS）。

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| (1) 背景，沒有紅色系 | PASS | `layout profile screen=0,0,913,901 bg=rgba(0,0,0,1.00)`。7 張截圖的 (5,5) 都是 (0,0,0)，紅色系像素（R − max(G, B) > 40）都是 0 |
| (2) 標題 | PASS | `title=352.2,363,208.6,38 font=32 weight=700 color=rgba(255,255,255,1.00)` |
| (2) 按鈕、頭像、名稱 | PASS | `btn=1 rect=304.5,417,96,125 radius=16 pad=12 ... avatar=316.5,429,72,72 avatar_radius=12 name=316.5,512,72,18 name_font=14 name_weight=400`。`btn=2 rect=408.5,417,96,125`，`btn=3 rect=512.5,417,96,125`，`gap=8` |
| (3) 滑鼠停在第 2 個按鈕 | PASS | `btn=2 ... state=hover bg=rgba(255,255,255,0.10) ... name_color=rgba(255,255,255,1.00)` |
| (4) 左右空白 | PASS | `cols=3 rows=1 group=304.5,417,304,125 margin_l=304.5 margin_r=304.5 gap=8` |
| 驗收 3：焦點 | PASS | `focus=1 ring=rgba(255,255,255,1.00) ring_w=2 ring_radius=16`。`key=right` 後 `t=4.000 profile service=netflix focus #2`，`focus=2 ring=rgba(255,255,255,1.00) ring_w=2 ring_radius=16` |
| 驗收 3：切換選單 | PASS | `t=6.501 profile service=netflix switched #2`，`t=10.000 ... menu switch count=3`，`t=13.000 ... focus #1` |
| 驗收 3：「關閉」 | PASS | `close=397,578,119.1,40 radius=20 pad=6,16 font=16 weight=400 ... bg=rgba(0,0,0,0.70) state=normal`。滑鼠停留：`bg=rgba(255,255,255,0.10) state=hover` |
| 驗收 4：行為不變 | PASS | `Esc`：`t=17.000 profile service=netflix menu closed; profile unchanged` |
| w3（1888x951）、f4（4 個設定檔） | 引用 | main 報告：PASS |
| 單元測試 | PASS | 引用 rc 的 `cargo test`（`docs/releases/v0.6.0-rc.1.log`）：`browse_profile::tests::layout_913x901 ... ok`。lib `925 passed; 0 failed; 4 ignored` |
| log | PASS | 2 次執行結束碼都是 0，`panic` 0 行 |

- 數值和 main 報告相同。名稱與「關閉」的字重 400，和 main 報告的附註相同（設計文件已記錄）。
- 帳號實測：這個任務只改樣式，不需要。
- 截圖判讀後已刪除。
