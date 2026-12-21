# qa 報告：UX-STYLE-HOME

- **Issue：** #331（PR #333）
- **合併 commit：** `a5c1aa80`（main，版本線 0.6.0）
- **執行檔：** 從 `a5c1aa80` 用 `git archive` build，31131648 bytes（和 platform 的大小相同），sha256 開頭 `c4f13961f4d0c218`
- **日期：** 2026-12-17 23:45～23:51 CST
- **方式：** `browse --fake tests/fixtures/browse`（假資料取自 `a5c1aa80` 的 `tests/`）。指令加主 tree 的 `tools/headless.sh`。設 `NFVIEW_UI_LAYOUT=1`、`OMNIPLAY_NO_AUDIO=1`、`timeout 90`。每次執行用新的暫時 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME`。視窗大小 `OMNIPLAY_WINDOW_SIZE=1248x591`、`1440x810`、`1888x951`。只用 `NFVIEW_UI_SCRIPT` 的按鍵、`hover=` 與 `wheel=`。沒有送服務的請求。負載：開始時 load average 13.55，結束時 5.22。
- **驗收來源：** issue #331 的 Acceptance Criteria 與 lead 留言（「合併後 qa 照 REQ-STY-002～005、010 實測，3 種大小各 1 次」）。另外參考 `docs/requirements/ux-style.md`，`docs/design/UX-STYLE-HOME.md`，`docs/test-reports/UX-STYLE-HOME.md`。容許誤差 ±1 邏輯像素（issue 的條件 2）。

## 結果：PASS

REQ-STY-002～005、010 在 3 種大小都符合，layout 行的數值和 platform 的報告相同。下面 3 點交 lead 與 pm 判斷，不影響本任務的判定：

1. 詳細頁的焦點框是 `#e1e1e1`，不是 `#ffffff`。REQ-STY-010 驗收 (3) 寫詳細頁。issue #331 的條件 3 改成展開卡片的按鈕。詳細頁也不在本任務的 Scope。展開卡片按鈕的焦點框是 `ring=2:ffffffff`，符合。
2. 紅色條件用 R>150、G<100、B<100。捲動後的截圖有 3286、4611、5572 個像素，1888 寬的其他截圖有 4 個。這些像素都在假資料的海報 `posters/p00.png` 內（棕橙色斜紋，例如 (157,99,45)）。遮掉海報卡片後是 0。platform 的條件（r ≥ 150、r − g ≥ 80、r − b ≥ 80）算同一張是 0。
3. REQ-STY-005 的 HD 標記沒有畫。設計文件 2.4 寫了理由：首頁卡片的資料（`TitleRef`）沒有畫質。驗收 (3) 的 HD 標記部分無法量。

## 對照表

1 種大小執行 1 次。A 是首頁與捲動，F 是只用按鍵的焦點，C2、C1、Cn 是展開第 2 張、第 1 張、最右邊完整的卡片。log 的 `window inner` 和設定值相同：`1248x591 ppp=1`、`1440x810 ppp=1`、`1888x951 ppp=1`。

### REQ-STY-002 頂端列

| 驗收 | 1248x591 | 1440x810 | 1888x951 | 判定 |
|---|---|---|---|---|
| (1) 高 80，左右 padding = L | `rect=0,0,1248,80 pad=36`。右端 `profile@1121,18,91,44`，1248 − 1212 = 36 | `rect=0,0,1440,80 pad=48`。`profile@1301,18,91,44`，1440 − 1392 = 48 | `rect=0,0,1888,80 pad=60`。`profile@1737,18,91,44`，1888 − 1828 = 60 | PASS |
| (2) 項目高 44、圓角 24、字級 16、間距 6 | `radius=24 font=16 gap=6`，`home@36,18,64,44`、`shows@106` → 106 − 100 = 6 | `home@48,18,64,44`、`shows@118` → 6 | `home@60,18,64,44`、`shows@130` → 6 | PASS |
| (3) 選取中與其他項目的顏色 | `sel_text=ffffffff sel_bg=ffffff33 text=ffffffb3`（0x33 = 0.2，0xb3 = 0.70）。截圖「首頁」項目內 (40,40) = (60,60,60) | 同左 | 同左 | PASS |
| 捲動前的底：漸層 | `bg=shade:000000cc`。截圖 (5,5) = (5,5,5)、(800,40) = (11,11,11)、(5,75) = (18,18,18) | 同左 | 同左 | PASS |
| (4) 捲 600 px 後位置不變、底 rgb(0,0,0) | `wheel=-15` 後，第 1 排從 `0@479`（第 2 排 702）到 `1@102`，捲了 600。`rect=0,0,1248,80 bg=000000ff`。截圖 (5,5)、(5,75)、(800,40)、(800,79) 都是 (0,0,0) | `rect=0,0,1440,80 bg=000000ff`，4 點都是 (0,0,0) | `rect=0,0,1888,80 bg=000000ff`，4 點都是 (0,0,0) | PASS |
| (5) 沒有服務的標誌 | 截圖的頂端列第 1 個項目是「首頁」，沒有標誌 | 同左 | 同左 | PASS |

### REQ-STY-003 排與卡片

| 驗收 | 1248x591（區間 1） | 1440x810（區間 2） | 1888x951（區間 3） | 判定 |
|---|---|---|---|---|
| 區間、卡片數 | `band=1 cols=4` | `band=2 cols=5` | `band=3 cols=6` | PASS |
| (4) 卡片寬高（公式） | `tile=284.2x159.9`，公式 284.25×159.89 | `tile=259.4x145.9`，公式 259.40×145.91 | `tile=285.5x160.6`，公式 285.50×160.59 | PASS |
| 卡片間距 8、圓角 | `step=292.2`（284.2 + 8）`gap=8 radius=8` | `step=267.4` `gap=8 radius=12` | `step=293.5` `gap=8 radius=12` | PASS |
| 右端露出下一張 | 第 5 張 x = 36 + 4 × 292.2 = 1204.8，露出 43.2 | 48 + 5 × 267.4 = 1385，露出 55 | 60 + 6 × 293.5 = 1821，露出 67 | PASS |
| (2) 排名稱字級、x、和卡片的間距 10 | `title_font=18 title_gap=10`，`titles=1@36,71,21` → 71 + 21 + 10 = 102 = `1@102` | `title_font=24`，`titles=1@48,64,28` → 64 + 28 + 10 = 102 = `1@102` | `title_font=24`，`titles=1@60,79,28` → 79 + 28 + 10 = 117 = `1@117` | PASS |
| (1) 排間距 32 | `row_gap=32`。第 1 排卡片底 102 + 159.9 = 261.9，第 2 排名稱 y 294 → 32.1 | 102 + 145.9 = 247.9，280 → 32.1 | 117 + 160.6 = 277.6，309 → 31.4 | PASS |
| (3) 前 3 排第 1 張卡片的 x = L | `x0=36`，`titles=1@36、2@36、3@36` | `x0=48`，3 排都是 48 | `x0=60`，3 排都是 60 | PASS |
| (5)「繼續觀看」排和其他排同大 | layout 只有 1 組 `tile=`，所有排共用。截圖中第 0 排和其他排同大 | 同左 | 同左 | PASS |

### REQ-STY-004「繼續觀看」的進度條

第 0 排第 1 張卡片（假資料 bookmark 120 / 2400 = 0.05）。卡片 x 與底邊取自同一時間的 `layout home`。

| 驗收 | 1248x591 | 1440x810 | 1888x951 | 判定 |
|---|---|---|---|---|
| (1) 寬是卡片寬的 60%，左右空白相同 | `92.8,633.9,170.5,3.0`。170.5 ÷ 284.25 = 0.600。左 92.8 − 36 = 56.8，右 320.25 − 263.3 = 56.95 | `99.9,626.9,155.6,3.0`。155.6 ÷ 259.4 = 0.600。左 51.9，右 51.9 | `117.1,641.6,171.3,3.0`。171.3 ÷ 285.5 = 0.600。左 57.1，右 57.1 | PASS |
| (2) 高 3，底邊在卡片底邊上方 0～3 | 高 3.0。卡片底 479 + 159.9 = 638.9，進度條底 636.9 → 2.0 | 486 + 145.9 = 631.9，629.9 → 2.0 | 486 + 160.6 = 646.6，644.6 → 2.0 | PASS |
| (3) 已看比例 = bookmark | `8.5:0.050`。其他：`17.1:0.100`、`25.6:0.150`、`34.1:0.200`（假資料 240/2400、360/2400、1140/5700） | `7.8:0.050`，第 5 張 `38.9:0.250`（1650/6600） | `8.6:0.050`，第 6 張 `51.4:0.300`（1908/6360） | PASS |
| (4) 顏色 | `track=808080ff watched=ffffffff` | 同左 | 同左 | PASS |

### REQ-STY-005 展開卡片

滑鼠停在卡片上 2 秒（`4:hover=…;6:shot=card.png`）。

| 驗收 | 1248x591 | 1440x810 | 1888x951 | 判定 |
|---|---|---|---|---|
| (1) 展開框寬高 | `card=257,192,426,399`（REQ 窄版 426×399） | `card=251,425,389,385`（REQ 沒有第 2 區間的值。設計文件：寬 = 卡片 × 1.5 = 389.1，高 = 圖高 218.8 + 166） | `card=282,446,428,407`（REQ 寬版 428×407） | PASS |
| (1) 圓角、陰影 | `radius=6 shadow=000000bf:0,3:10`（0xbf = 0.749） | 同左 | 同左 | PASS |
| (2) 按鈕大小、底色、間距 8 | `play=273,450,34,34 mylist=315,448,38,38`，273 + 34 + 8 = 315。中心 y 都是 467。`btn_bg=2a2a2a99`（0x99 = 0.6）`play_bg=ffffffff`。截圖：框底 (300,570) = (24,24,24)，圓形按鈕內 (324,457) = (35,35,35)，播放鍵 (290,452) = (255,255,255) | `play=267,662,34,34 mylist=309,660,38,38` | `play=298,705,34,34 mylist=340,703,38,38`。截圖 (340,840) = (24,24,24)，(349,710) = (35,35,35) | PASS |
| (3) 資訊文字 | `text=bcbcbcff font=16`。截圖有「影集」與「4 分鐘/40 分鐘」 | 同左 | 同左 | PASS |
| (3) HD 標記 | 不畫（設計文件 2.4：首頁資料沒有畫質） | 同左 | 同左 | 無法量 |
| (4) 第 1 張的展開框在視窗內 | `card=36,192,426,399`：左 36 = 卡片左邊，底 591 = 視窗高 | `card=48,425,389,385`：底 810 | `card=60,446,428,407`：底 853 | PASS |
| (4) 最右邊完整卡片的展開框在視窗內 | 第 4 張 `card=771,192,426,399`：右 1197（卡片右邊 1196.85） | 第 5 張 `card=988,425,389,385`：右 1377 | 第 6 張 `card=1385,446,428,407`：右 1813 | PASS |

### REQ-STY-010 鍵盤焦點

只用按鍵：`2:key=enter;4:shot=focustile.png;4.5:key=up;5:key=up;6:shot=focusbar.png;6.5:key=right;7.5:shot=focusbar2.png`。展開卡片按鈕：C 腳本的 `6.3:key=tab`。

| 驗收 | 1248x591 | 1440x810 | 1888x951 | 判定 |
|---|---|---|---|---|
| (1) 頂端列項目：白框粗 2 | `focus=36,18,64,44 ring=2:ffffffff` → 右鍵後 `focus=106,18,64,44`。截圖 (105,40) = (255,255,255)、(104,40) = (249,249,249)、(103,40) = (11,11,11)；上緣 (138,17)、(138,16) 都是 (255,255,255) | `48` → `118`，(117,40) = 255、(116,40) = 249 | `60` → `130`，(129,40) = 255、(128,40) = 249 | PASS |
| (2) 卡片：白框粗 2，圓角同卡片 | `tile=36,479,284,160 ring=2:ffffffff radius=8`。截圖 (35,550)、(34,550) = (255,255,255)，(33,550) = (18,18,18) | `tile=48,486,259,146 ring=2:ffffffff radius=12`。(47,550)、(46,550) = 255 | `tile=60,486,286,161 ring=2:ffffffff radius=12`。(59,560)、(58,560) = 255 | PASS |
| (3) 展開卡片按鈕：圓形白框 | `focus=play:268,445,44,44`（播放鍵 34 + 2 × 5）。截圖 (267,467) = (206,206,206)、(268,467) = (255,255,255)、(270,467) = (24,24,24) | `focus=play:262,657,44,44` | `focus=play:293,700,44,44` | PASS |
| (3) 詳細頁的按鈕（參考） | 焦點在「加入我的清單」：框在 x 476～477，顏色 (225,225,225)。換到播放鍵：(155,276) = (225,225,225)。詳細頁還是舊樣式 | － | － | 不在本任務 Scope |
| 焦點框沒有紅色 | 所有 `ring=` 都是 `ffffffff` | 同左 | 同左 | PASS |

### 紅色像素

條件 R>150、G<100、B<100。27 張截圖（A 2 張、F 3 張、C2／C1／Cn 各 2 張，× 3 種大小）。

| 截圖 | 1248x591 | 1440x810 | 1888x951 |
|---|---|---|---|
| home.png | 0 | 0 | 4 |
| scrolled.png | 3286 | 4611 | 5572 |
| focustile／focusbar／focusbar2 | 0／0／0 | 0／0／0 | 4／4／4 |
| C2、C1、Cn 的 card／cardfocus | 都是 0 | 都是 0 | 都是 4 |
| 遮掉海報卡片後（scrolled、1888 的 home、focustile、focusbar2、C2 card、Cn cardfocus） | 0 | 0 | 0 |

- 有紅色像素的位置都在海報卡片內。1888 的 4 個是第 3 排第 1 張卡片的上緣：`(203,947) (202,948) (180,950) (223,950)`。
- 假資料的圖片中，只有 `posters/p00.png`（15178 個）與 `backdrops/b0.png`（27805 個）符合條件。p00 是棕橙色斜紋，例如 `(157,99,45)` 與 `(150,94,43)`。
- 用 platform 的條件算 A1248x591 的 scrolled.png：`platform_rule=0`。用 qa 的條件（R>150、G<100、B<100）：`brief_rule=3286`。
- 介面本身（頂端列、排名稱、焦點框、展開卡片的框與按鈕、進度條）沒有紅色。

## 和 platform 報告的差異

| 項目 | platform | qa | 說明 |
|---|---|---|---|
| layout 數值 | 見 platform 的結果表 | 頂端列、卡片、捲動後的排、進度條、展開卡片、焦點，數值都相同 | 無差異 |
| 紅色像素 | 21 張都是 0 | 捲動後 3286～5572，1888 寬 4 | 條件不同。都在假資料海報 p00 內，遮掉後 0 |
| 展開卡片的測試位置 | 第 2 張 | 第 1 張、第 2 張、最右邊完整的卡片 | REQ-STY-005 (4) 要量兩端的卡片 |
| 早期的焦點 y | F 腳本第 1 行 345／352 | 相同（`tile=36,345` 與 `48,352`、`60,352`），之後是 479／486 | 和 platform 的說明相同，在選設定檔前印出 |

## 原始資料

工作目錄 `run/<名稱>/log.txt`。截圖判讀後已刪除。log 沒有 `panic`，所有執行結束碼 0。log 中的服務只有 `--fake` 的假目錄（`fake catalog service=disney rows=3 fail=[]`），沒有 http 請求。

### A（`2:key=enter;5:shot=home.png;6:wheel=-15;7.5:shot=scrolled.png;8.5:key=q`）

1248x591，截圖前：

```
[ui] window inner=1248x591 ppp=1
[ui] layout bar rect=0,0,1248,80 pad=36 bg=shade:000000cc font=16 radius=24 gap=6 text=ffffffb3 sel_text=ffffffff sel_bg=ffffff33 focus=- ring=2:ffffffff items=home@36,18,64,44:32:sel shows@106,18,64,44:32 movies@176,18,64,44:32 new@246,18,96,44:64 my@348,18,96,44:64 languages@450,18,128,44:96 search@1040,18,75,44:41 profile@1121,18,91,44:61
[ui] layout home tile=284.2x159.9 ratio=1.778 cols=4 peek=0.15 x0=36 step=292.2 rows=0@479 band=1 radius=8 gap=8 row_gap=32 title_gap=10 title_font=18 titles=0@36,448,21
[ui] layout progress track=808080ff watched=ffffffff bars=0:0@92.8,633.9,170.5,3.0:8.5:0.050,0:1@385.1,633.9,170.6,3.0:17.1:0.100,0:2@677.3,633.9,170.5,3.0:25.6:0.150,0:3@969.6,633.9,170.6,3.0:34.1:0.200
[ui] layout focus tile=36,479,284,160 ring=2:ffffffff radius=8
```

1248x591，捲動後：

```
[ui] layout bar rect=0,0,1248,80 pad=36 bg=000000ff font=16 radius=24 gap=6 ...
[ui] layout home tile=284.2x159.9 ratio=1.778 cols=4 peek=0.15 x0=36 step=292.2 rows=1@102,2@325,3@548 band=1 radius=8 gap=8 row_gap=32 title_gap=10 title_font=18 titles=1@36,71,21,2@36,294,21,3@36,517,21
```

1440x810，截圖前與捲動後：

```
[ui] window inner=1440x810 ppp=1
[ui] layout bar rect=0,0,1440,80 pad=48 bg=shade:000000cc font=16 radius=24 gap=6 text=ffffffb3 sel_text=ffffffff sel_bg=ffffff33 focus=- ring=2:ffffffff items=home@48,18,64,44:32:sel shows@118,18,64,44:32 movies@188,18,64,44:32 new@258,18,96,44:64 my@360,18,96,44:64 languages@462,18,128,44:96 search@1220,18,75,44:41 profile@1301,18,91,44:61
[ui] layout home tile=259.4x145.9 ratio=1.778 cols=5 peek=0.21 x0=48 step=267.4 rows=0@486,1@702 band=2 radius=12 gap=8 row_gap=32 title_gap=10 title_font=24 titles=0@48,448,28,1@48,664,28
[ui] layout progress track=808080ff watched=ffffffff bars=0:0@99.9,626.9,155.6,3.0:7.8:0.050,0:1@367.3,626.9,155.6,3.0:15.6:0.100,0:2@634.7,626.9,155.6,3.0:23.3:0.150,0:3@902.1,626.9,155.6,3.0:31.1:0.200,0:4@1169.5,626.9,155.6,3.0:38.9:0.250
[ui] layout focus tile=48,486,259,146 ring=2:ffffffff radius=12
[ui] layout bar rect=0,0,1440,80 pad=48 bg=000000ff ...
[ui] layout home tile=259.4x145.9 ratio=1.778 cols=5 peek=0.21 x0=48 step=267.4 rows=1@102,2@318,3@534,4@750 band=2 radius=12 gap=8 row_gap=32 title_gap=10 title_font=24 titles=1@48,64,28,2@48,280,28,3@48,496,28,4@48,712,28
```

1888x951，截圖前與捲動後：

```
[ui] window inner=1888x951 ppp=1
[ui] layout bar rect=0,0,1888,80 pad=60 bg=shade:000000cc font=16 radius=24 gap=6 text=ffffffb3 sel_text=ffffffff sel_bg=ffffff33 focus=- ring=2:ffffffff items=home@60,18,64,44:32:sel shows@130,18,64,44:32 movies@200,18,64,44:32 new@270,18,96,44:64 my@372,18,96,44:64 languages@474,18,128,44:96 search@1656,18,75,44:41 profile@1737,18,91,44:61
[ui] layout home tile=285.5x160.6 ratio=1.778 cols=6 peek=0.23 x0=60 step=293.5 rows=0@486,1@717,2@947 band=3 radius=12 gap=8 row_gap=32 title_gap=10 title_font=24 titles=0@60,448,28,1@60,679,28,2@60,909,28
[ui] layout progress track=808080ff watched=ffffffff bars=0:0@117.1,641.6,171.3,3.0:8.6:0.050,0:1@410.6,641.6,171.3,3.0:17.1:0.100,0:2@704.1,641.6,171.3,3.0:25.7:0.150,0:3@997.6,641.6,171.3,3.0:34.3:0.200,0:4@1291.1,641.6,171.3,3.0:42.8:0.250,0:5@1584.6,641.6,171.3,3.0:51.4:0.300
[ui] layout focus tile=60,486,286,161 ring=2:ffffffff radius=12
[ui] layout bar rect=0,0,1888,80 pad=60 bg=000000ff ...
[ui] layout home tile=285.5x160.6 ratio=1.778 cols=6 peek=0.23 x0=60 step=293.5 rows=1@117,2@347,3@578,4@808 band=3 radius=12 gap=8 row_gap=32 title_gap=10 title_font=24 titles=1@60,79,28,2@60,309,28,3@60,540,28,4@60,770,28
```

捲動前後的截圖取樣：

```
A1248x591/home.png 1248x591 red=0 (5,5)=(5,5,5) (5,75)=(18,18,18) (800,40)=(11,11,11) (800,79)=(18,18,18)
A1248x591/scrolled.png 1248x591 red=3286 (5,5)=(0,0,0) (5,75)=(0,0,0) (800,40)=(0,0,0) (800,79)=(0,0,0)
A1440x810/home.png 1440x810 red=0 (5,5)=(5,5,5) (5,75)=(18,18,18) (800,40)=(11,11,11) (800,79)=(18,18,18)
A1440x810/scrolled.png 1440x810 red=4611 (5,5)=(0,0,0) (5,75)=(0,0,0) (800,40)=(0,0,0) (800,79)=(0,0,0)
A1888x951/home.png 1888x951 red=4 (5,5)=(5,5,5) (5,75)=(18,18,18) (800,40)=(11,11,11) (800,79)=(18,18,18)
A1888x951/scrolled.png 1888x951 red=5572 (5,5)=(0,0,0) (5,75)=(0,0,0) (800,40)=(0,0,0) (800,79)=(0,0,0)
A1248x591/scrolled.png red_outside_posters=0
A1440x810/scrolled.png red_outside_posters=0
A1888x951/scrolled.png red_outside_posters=0
A1888x951/home.png red_outside_posters=0
```

### F（只用按鍵的焦點）

```
1248x591  focus tile=36,479,284,160 ring=2:ffffffff radius=8 | key=up, key=up → bar focus=36,18,64,44 ring=2:ffffffff | key=right → focus=106,18,64,44
1440x810  focus tile=48,486,259,146 ring=2:ffffffff radius=12 | bar focus=48,18,64,44 | → focus=118,18,64,44
1888x951  focus tile=60,486,286,161 ring=2:ffffffff radius=12 | bar focus=60,18,64,44 | → focus=130,18,64,44
F1248x591/focustile.png red=0 (35,550)=(255,255,255) (34,550)=(255,255,255) (33,550)=(18,18,18) (37,550)=(87,36,126)
F1440x810/focustile.png red=0 (47,550)=(255,255,255) (46,550)=(255,255,255) (45,550)=(18,18,18)
F1888x951/focustile.png red=4 (59,560)=(255,255,255) (58,560)=(255,255,255) (57,560)=(18,18,18)
F1248x591/focusbar2.png red=0 (105,40)=(255,255,255) (104,40)=(249,249,249) (103,40)=(11,11,11) (138,17)=(255,255,255) (138,16)=(255,255,255)
F1440x810/focusbar2.png red=0 (117,40)=(255,255,255) (116,40)=(249,249,249) (115,40)=(11,11,11) (150,17)=(255,255,255) (150,16)=(255,255,255)
F1888x951/focusbar2.png red=4 (129,40)=(255,255,255) (128,40)=(249,249,249) (127,40)=(11,11,11) (162,17)=(255,255,255) (162,16)=(255,255,255)
F1888x951/focustile.png red_outside_posters=0
F1888x951/focusbar2.png red_outside_posters=0
```

### C（`2:key=enter;4:hover=<x>,<y>;6:shot=card.png;6.3:key=tab;7:shot=cardfocus.png;8:key=q`）

```
C2-1248x591 hover=470,530   card row=0 col=1 card=257,192,426,399 play=273,450,34,34 mylist=315,448,38,38 info=630,448,38,38 radius=6 shadow=000000bf:0,3:10 bg=181818ff btn_bg=2a2a2a99 play_bg=ffffffff text=bcbcbcff font=16 focus=play:268,445,44,44
C2-1440x810 hover=445,559   card row=0 col=1 card=251,425,389,385 play=267,662,34,34 mylist=309,660,38,38 info=586,660,38,38 radius=6 shadow=000000bf:0,3:10 bg=181818ff btn_bg=2a2a2a99 play_bg=ffffffff text=bcbcbcff font=16 focus=play:262,657,44,44
C2-1888x951 hover=496,566   card row=0 col=1 card=282,446,428,407 play=298,705,34,34 mylist=340,703,38,38 info=656,703,38,38 radius=6 shadow=000000bf:0,3:10 bg=181818ff btn_bg=2a2a2a99 play_bg=ffffffff text=bcbcbcff font=16 focus=play:293,700,44,44
C1-1248x591 hover=178,530   card row=0 col=0 card=36,192,426,399 ... focus=play:47,445,44,44
C1-1440x810 hover=178,559   card row=0 col=0 card=48,425,389,385 ... focus=play:59,657,44,44
C1-1888x951 hover=203,566   card row=0 col=0 card=60,446,428,407 ... focus=play:71,700,44,44
Cn-1248x591 hover=1054,530  card row=0 col=3 card=771,192,426,399 ... focus=play:782,445,44,44
Cn-1440x810 hover=1247,559  card row=0 col=4 card=988,425,389,385 ... focus=play:999,657,44,44
Cn-1888x951 hover=1670,566  card row=0 col=5 card=1385,446,428,407 ... focus=play:1396,700,44,44
C2-1248x591/card.png red=0 (300,570)=(24,24,24) (324,457)=(35,35,35) (276,453)=(24,24,24) (290,452)=(255,255,255) (284,467)=(203,203,203)
C2-1888x951/card.png red=4 (340,840)=(24,24,24) (349,710)=(35,35,35) (301,708)=(24,24,24)
C2-1248x591/cardfocus.png red=0 (266,467)=(24,24,24) (267,467)=(206,206,206) (268,467)=(255,255,255) (269,467)=(73,73,73) (270,467)=(24,24,24)
C2-1888x951/card.png red_outside_posters=0
Cn-1888x951/cardfocus.png red_outside_posters=0
```

### D（參考：詳細頁，`2:key=enter;4:key=enter;6:shot=detail.png;6.5:key=tab;7.5:shot=detailfocus.png;8:key=tab;9:shot=detailfocus2.png;10:key=q`，1248x591）

```
[browse] t=4.000 page=details open id=81034 kind=show
[ui] mylist details id=81034 button=add focus=mylist rect=478,256,148,40
[browse] t=6.500 details focus=mylist
[ui] mylist details id=81034 button=add focus=play rect=478,256,148,40
[browse] t=8.000 details focus=play
D1248x591/detailfocus.png red=0 (475,276)=(15,49,19) (476,276)=(225,225,225) (477,276)=(225,225,225) (478,276)=(55,55,55)
D1248x591/detailfocus2.png red=0 (155,276)=(225,225,225) (156,276)=(55,55,55) (477,276)=(15,49,19)
```

## v0.6.0-rc.1 重測

- **版本：** v0.6.0-rc.1（`ac350aa67`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `cfbbd0cc7c7c384a`）
- **判定：** PASS（不用帳號的範圍）
- **日期：** 2026-12-21 10:31～10:33 CST
- **執行環境：** 每次執行用新的暫時 `HOME` 與 4 個 `XDG_*`。指令加主 tree 的 `tools/headless.sh`。設 `OMNIPLAY_NO_AUDIO=1`、`NFVIEW_UI_LAYOUT=1`、`timeout 90`。假資料是 `ac350aa67` 的 `tests/fixtures/browse`。視窗 `1248x591`（log：`window inner=1248x591 ppp=1`）。負載 load1 是 20.39。log 沒有 http 請求。
- **重跑：** main 報告的 A 腳本（`2:key=enter;5:shot=home.png;6:wheel=-15;7.5:shot=scrolled.png;8.5:key=q`）與 C2 腳本（`2:key=enter;4:hover=470,530;6:shot=card.png;6.3:key=tab;7:shot=cardfocus.png;8:key=q`），各 1 次。其他大小與 F 腳本引用 main 的結果（PASS）。

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| REQ-STY-002 (1)(2)(3) 頂端列 | PASS | `layout bar rect=0,0,1248,80 pad=36 bg=shade:000000cc font=16 radius=24 gap=6 text=ffffffb3 sel_text=ffffffff sel_bg=ffffff33 ring=2:ffffffff items=home@36,18,64,44:32:sel shows@106,... profile@1121,18,91,44:61`。和 main 相同 |
| REQ-STY-002 捲動前的漸層 | PASS | 截圖 (5,5)=(5,5,5)、(5,75)=(18,18,18)、(800,40)=(11,11,11)、(800,79)=(18,18,18)。和 main 相同 |
| REQ-STY-002 (4) 捲動後底是黑色 | PASS | 捲動後 `layout bar rect=0,0,1248,80 pad=36 bg=000000ff`。截圖 4 點都是 (0,0,0)。注意：rc 有滾輪慣性（DEF-WHEEL-INERTIA），`wheel=-15` 的目標是 1500，截圖時 `pos=1157.89`（main 是捲 600 後停住） |
| REQ-STY-003 排與卡片 | PASS | `layout home tile=284.2x159.9 ratio=1.778 cols=4 peek=0.15 x0=36 step=292.2 rows=0@479 band=1 radius=8 gap=8 row_gap=32 title_gap=10 title_font=18 titles=0@36,448,21`。和 main 相同 |
| REQ-STY-004 進度條 | PASS | `layout progress track=808080ff watched=ffffffff bars=0:0@92.8,633.9,170.5,3.0:8.5:0.050,0:1@385.1,633.9,170.6,3.0:17.1:0.100,...`。和 main 相同 |
| REQ-STY-005 展開卡片 | PASS | `layout card row=0 col=1 card=257,192,426,399 play=273,450,34,34 mylist=315,448,38,38 info=630,448,38,38 radius=6 shadow=000000bf:0,3:10 bg=181818ff btn_bg=2a2a2a99 play_bg=ffffffff text=bcbcbcff font=16`。截圖 (300,570)=(24,24,24)、(324,457)=(35,35,35)、(290,452)=(255,255,255)。和 main 相同 |
| REQ-STY-010 焦點框 | PASS | 卡片：`layout focus tile=36,479,284,160 ring=2:ffffffff radius=8`。展開卡片按鈕：`focus=play:268,445,44,44`，截圖 (267,467)=(206,206,206)、(268,467)=(255,255,255)、(270,467)=(24,24,24)。和 main 相同 |
| 其他 2 種大小、F 腳本、紅色像素 | 引用 | main 報告：PASS |
| 單元測試 | PASS | 引用 rc 的 `cargo test`（`docs/releases/v0.6.0-rc.1.log`）：`browse_home::tests::bar_layout_browse_menu ... ok`、`theme::tests::home_band_table ... ok`、`theme::tests::width_band ... ok`。lib `925 passed; 0 failed; 4 ignored` |
| log | PASS | 2 次執行結束碼都是 0，`panic` 0 行 |
| 使用者桌面上的卡片展開速度 | 未驗證 | pm 計畫第 4 節 |
| 帳號實測 | － | 見本節的「Netflix 帳號確認」 |

- 截圖判讀後已刪除。

### Netflix 帳號確認（2026-12-21，租約 RC-v0.6.0-NF）

- **依據：** `handoff/RC-v0.6.0-pm.md` 第 3 節。lead 發的租約，10:30 歸還。
- **方式：** `tools/nflease.py run` 開 rc.1 的 `browse` 1 次（10:29:03～10:29:46）。加主 tree 的 `tools/headless.sh`，聲音送到它的無聲裝置。設 `NFVIEW_AUDIO_STATS=1` 與 `NFVIEW_UI_LAYOUT=1`。不截圖。
- **腳本：** t=8 滑鼠移到第 0 排第 1 張，t=9.5 點卡片的 ▶，t=22 按 `→`（跳轉 1 次），t=34 按 `Esc`。
- **使用者的程序：** 開始前看使用者 browse 的 log，在 Netflix 首頁，沒有播放。

| 項目 | 結果 | log |
|---|---|---|
| 首頁的 Pinot | PASS | `[catalog] pinot cache: read from models.graphql assignment`，`section=netflix ready title=Netflix rows=20`。`pinot failed` 0 行，`pinot errors` 0 行 |
| 卡片 ▶ 直接播放 | PASS | `card play id=81739044`、`play direct load ... kind=show`、`play pick season=1 episode=6 id=81739063 resume=true`、`play request ... direct=true`、`play start position ... start_s=2282 (bookmark)`、`loading hide reason=frame`。`page=details open` 0 行 |
| 預設音軌 | PASS | `[nfsource] audio default lang=ko index=0 native=yes`。stats `track=韓語 [原始]` |
| 跳轉 | PASS | `seek via=right target=2299.867 from=2289.867`，`seek lowres=on generation 2`，`seek first frame ... after 343 ms`，`seek lowres end generation 2: back to 1920x1080 ... 698.0 ms after the seek` |
| 結束與 license | PASS | t=34.462 `play end id=81739063 via=Esc license released ... release_ms=447`，`page=home back from play id=81739044 top=0`。`license request` 1 次。`E123`、`Quota`、`LEASE WARN` 0 行，`panic` 0 行，結束碼 0 |
| 主打區 | 未驗證 | `billboard service=netflix id=83143797`（可以播放的電影）。主打區是季或還沒上線的情況沒有遇到，`[catalog] billboard:` 0 行 |
