# qa 報告：DEF-DETAIL-RIGHTCOL-NF

- **Issue：** #429（PR #431）。合併 commit `56cf1e81`（0.7.0）。
- **驗收：** 交接單 `wt/lead-build/rightcol-nf-fix.md` 第 3 節第 7 點（Netflix 實測）。第 1～6 點由 platform 驗證，見 `docs/test-reports/DEF-DETAIL-RIGHTCOL-NF.md`。
- **判定：** PASS（第 7 點）。右欄的個數和網頁版不同，記在下方，交 triage 判斷。
- **日期：** 2026-12-22 20:44（r1）、20:51（r2）、21:04（網頁版）
- **版本：** v0.7.0-rc.1（`db917099`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `31af36fd17610953`）
- **租約：** `RC-v0.7.0`（lead 發，到 21:39）。qa 在 21:05 歸還。
- **執行方式：** `tools/nflease.py run -- tools/headless.sh omniplay-rc browse`（主 tree 的工具）。設 `OMNIPLAY_NO_AUDIO=1` 與 `NFVIEW_UI_LAYOUT=1`。視窗 1280x720。
- **開詳細頁：** 搜尋片名，按 `Enter` 2 次。背景的檢查程式在每次 `Enter` 前讀 log 的頁面與焦點，不符就結束 omniplay。這次沒有結束。
- **log：** 寫檔前過濾 `eyJ`、`Bearer` 與 URL 參數。只在 qa scratchpad，不進 repo。
- **網頁版：** lead 開的測試瀏覽器（CDP `127.0.0.1:9336`，無頭），選第 2 個設定檔，用 `Page.navigate` 開 `/title/<id>`。只讀 DOM，不截圖。

## 結果

| 項目 | omniplay（rc.1） | 網頁版 |
|---|---|---|
| 81642096 的右欄 | `right=演員,類型,節目性質` | 演員 3 位加「更多」、類型 3 個、節目性質 2 個 |
| 81642096 的資料個數 | `[catalog] detailmodal right cast=27 genres=5 moods=10 displayable=10` | 「關於」區：演員 27、類型 5、節目性質 2 |
| 81642096 的進度 | `progress=0.940:22 分鐘/23 分鐘` | `22 分鐘/23 分鐘` |
| 81642096 的集長度 | — | 集清單每集 `23 分鐘` |
| 電影 83162991 的右欄 | `right=演員,類型,電影性質` | （沒有開） |
| 83162991 的資料個數 | `cast=13 genres=5 moods=10 displayable=10` | — |

- 右欄有演員、類型、節目性質。電影的第 3 行是「電影性質」。PASS。
- 演員多於 3 位時有「更多」：layout 行 `more=1`（r1、r2 都有）。PASS。
- 進度：交接單寫「8 分鐘/23 分鐘」，條件是書籤沒有改變。使用者在 12-22 看了第 15 集，書籤改變了。omniplay 的「22 分鐘/23 分鐘」和網頁版同一時間的值相同。`play pick season=1 episode=15 id=81642112 resume=true`。PASS。
- 81642096 開詳細頁時 `DetailModal` 1 次，沒有重送。license 0 行，E123 0 行。

## 個數的差異（交 triage）

- 節目性質：omniplay 讀到 `moods=10 displayable=10`。網頁版的右欄與「關於」都是 2 個。差 8 個。
- 類型：omniplay 讀到 `genres=5`。網頁版的右欄是 3 個，「關於」是 5 個。
- 演員：omniplay `cast=27`，網頁版「關於」27 位。相同。
- [推論] 網頁版的節目性質可能用另一個欄位或另一種篩選。omniplay 的 log 只有個數，qa 沒有比對名稱。
- 照交接單第 3 節第 7 點，個數不同時交 triage 判斷是否限制個數。

## 沒有確認的項目

- 預告播放前後的右欄（n3）：81642096 沒有預告（`[catalog] trailers n=0`，`detail trailer=no`），沒有做。
- 網頁版另記 1 部影集 70136117。omniplay 沒有開這部片。
  - 右欄：演員 3 位加「更多」、類型 3、節目性質 1、創作者 1。
  - 「關於」：演員 10、類型 3、節目性質 1。
