# qa 報告：DEF-EP-UNRELEASED

- **Issue：** #525（PR #526）
- **合併 commit：** `58b397c1`（0.16.0）。測試報告 commit `e7bee728`。
- **執行檔：** main `58b397c1` 用 `git archive` 取出後 build（32569904 bytes）。
- **日期：** 2026-12-24
- **版本：** v0.16.0-rc.1（`055ec553`）。`58b397c1` 與 `055ec553` 的 `src`、`tests` 相同。
- **判定：** PASS。決定 166 的片尾位置在 v0.17.0-rc.1 實測（見「決定 166 實測」一節）。

## 方式（假資料）

- 指令：主 tree 的 `tools/headless.sh` 加 `browse --fake <58b397c1 的 tests/fixtures/browse>`。每次執行都設暫時的 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME`，加 `NFVIEW_UI_LAYOUT=1` 與 `OMNIPLAY_NO_AUDIO=1`。
- 腳本：選設定檔，點頂端列的「搜尋」，輸入「未上線測試」，點結果開詳細頁。用 `Down` 把焦點移到集清單。
- 截圖看完刪除，不進 repo。

## 結果（假資料）

| 驗收條件（REQ-UX-071） | 結果 | 判定 |
|---|---|---|
| (1) 集清單 6 集，順序不變；第 5、6 集的樣式與文字 | log：`episodes season=89961 unavailable=2`、`page=episodes ready … count=6`。截圖：第 5 集在長度的位置寫「於 12 月 31 日上線」，第 6 集寫「即將上線」。2 集都沒有簡介與進度條。縮圖與文字的顏色和第 1～4 集相同 | PASS |
| (2) 點第 5 集、第 6 集按 `Enter`：不播放 | `episode unavailable id=89950106`（`Enter`）、`episode unavailable id=89950105`（`Enter` 與點選各 1 行）。log 沒有 `play service=` | PASS |
| (3) 進度指向第 5 集：播放鍵選第 4 集 | `play pick season=1 episode=4 id=89950104 resume=false` | PASS |
| (4) 播第 4 集：沒有下一集 | 第 4 集的片尾位置是 20 秒。播到約 35 秒，log 沒有 `next: countdown start`。控制列沒有下一集鈕。按 `N` 沒有換集。對照：第 3 集在 20 秒時 `next: countdown start pos=20.002 credits=20`，5 秒後播第 4 集，控制列有下一集鈕 | PASS |
| (5) 選集面板點第 5 集：不換集 | `next: panel open … episodes=1,2,3,4,5,6 current=4`。面板中第 5 集寫「於 12 月 31 日上線」，第 6 集寫「即將上線」。選第 5、6 集：`next: panel pick episode=5 via=panel-key (not out yet; no change)`，第 6 集相同。播放繼續 | PASS |
| (6) 沒有上線狀態的假資料：都可以播放 | 89303：`episodes season=89453 unavailable=0`。89302：2 季都是 `unavailable=0`。播放鍵照舊選目前集（`resume=true`） | PASS |
| REQ-UX-075 (3)：右鍵與選單鍵不開選單 | 右鍵第 5、6 集、焦點在第 6 集按選單鍵：log 沒有 `context open`。右鍵第 4 集：`context open at=episode items=play` | PASS |
| (8) 請求與快取 | platform 報告：`seasons_and_episodes_graphql`、`episodes_fall_back_to_falcor` 等測試都是 ok | PASS（單元測試） |

## 備註

1. 焦點在還沒上線的集時，縮圖中央仍有播放圖示，和其他集相同。REQ-UX-071 規定滑鼠停留的外觀照其他集，所以不算缺陷。按下不會播放。

## v0.16.0-rc.1

- 執行檔：`omniplay-rc`，`--version` 是 `055ec553`。
- 假資料的一行試播重跑：`episodes season=89961 unavailable=2`，`play pick season=1 episode=4`，第 5、6 集各 1 行 `episode unavailable`，右鍵第 6 集沒有選單。

## Netflix（租約 DEF-EP-UNRELEASED+Q-VTT-TSMAP，`omniplay-rc`）

- 方式：`tools/nflease.py run -- tools/headless.sh omniplay-rc browse`，用 `NFVIEW_UI_SCRIPT` 搜尋片名，開詳細頁。log 寫檔前過濾。
- (7) 《夢響年代》（81987919），只開詳細頁：
  - log：`episodes season=81987920 unavailable=7`，`page=episodes ready … count=22`。網頁版的觀察（`docs/qa/NF-OBS-12E16.md` 第 12 項、`docs/qa/NF-OBS-LINKS.md` E 節）是第 16～22 集還沒上線，共 7 集，數字相同。
  - 焦點移到第 22 集按 `Enter`：`episode unavailable id=81987986`。第 21 集：`episode unavailable id=81987985`。log 沒有 `play service=`，沒有 license 的行。
  - 焦點在第 21 集按選單鍵：log 沒有 `context open`。
  - 判定：PASS。
- 3 次開詳細頁的執行都沒有 license 的行。

## 決定 166 實測（2026-12-24 06:28，v0.17.0-rc.1）

- 執行檔：`omniplay-rc`（v0.17.0-rc.1，`381227e2`）。`381227e2` 包含 `58b397c1`。
- 方式：`tools/nflease.py run -- tools/headless.sh omniplay-rc browse`。在首頁「請繼續觀賞」選《德魯納酒店》（81205849），開詳細頁，按播放。播約 33 秒，按 Esc。
- 播放的集：`play pick season=1 episode=1 id=81205851 resume=true`，`play start position id=81205851 start_s=2798 (bookmark)`。
- 片尾位置：`[browse] t=14.282 credits id=81205851 source=falcor ms=449`，接著 `[ui] next: credits position 4417 s from the late read`。服務給的片尾位置是 4417 秒，等於這集的長度（4417 秒）。
- 片頭位置：`[ui] skip intro: (none)`。這集沒有片頭位置，「跳過片頭」沒有出現。
- 結束：`play end id=81205851 via=Esc license released report_ms=0 release_ms=481`。沒有 E123。
- 書籤：播前 2798 秒，播後 2829 秒。
- 判定：PASS。

## 沒有驗證的項目

- 片尾位置在片尾之前的集：這次的集，服務給的片尾位置等於集的長度。片尾位置比長度短的集（「下一集」在片尾開始時出現）沒有實測。只有單元測試 `late_credits_read`、`episode_credits_read_once` 通過（platform）。
- 第 1 次的播放是電影（83162991，X1-WIN-T3P 的 E123 確認），log 沒有 `credits` 行，是預期的結果。
