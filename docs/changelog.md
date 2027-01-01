# Changelog

各版本的變更紀錄。每一版的段落在出版正式版前由 pm 寫入，格式見 `docs/workflow/release.md`。

## v0.29.0

YouTube 字幕預設語言與記憶、Shorts 區塊翻頁、登入修正。

### YouTube

- 字幕：YouTube 字幕預設開，依服務共用的語言設定選軌。記住使用者選的語言與「關閉」（Y-SUBS-LANG、Y-SUBS-REMEMBER、Y-SUBS-CARRY-OFF）。
  - 廣告之後的影片沿用使用者的字幕選擇。
- Shorts 區塊：每頁 5 張，左右鍵與方向鍵翻頁。第一張卡的左鍵照舊（Y-SHORTS-PAGING）。
- 控制列顯示影片標題（DEF-YT-BAR-TITLE）。展開卡沒有頻道名稱時，用觀看的頻道名稱（DEF-YT-EXPAND-CHANNEL）。
- 登入：缺 `SAPISID` 的 cookie 不保存也不使用。首頁的「登入已失效」提示在卡片為 0 張時也顯示（DEF-YT-COOKIE-PARTIAL）。
- 直播：播放路徑（engine 與 SABR）已合併，但首頁還沒有「直播中」分類，使用者目前看不到直播（Y-LIVE-ENGINE、Y-LIVE-SABR 是內部變更）。

### Netflix

- 錯誤碼 7 且內部碼不是 205000 時，不當成需要重新登入（DEF-NF-205064，第 1 部分）。

### 已知問題

- 直播的播放只在 `adPlacements` 空的直播上開放，其他直播在開始前停止，文字與 REQ-YT-221 一致。
- 直播的 UI 分類（Y-LIVE-UI）還沒做。
- 看門狗的 GitHub 速率限制處理（DEF-GH-RATELIMIT）是內部變更，不影響使用者。

## v0.28.0

YouTube 首頁顯示 Shorts 區塊。

### YouTube

- 首頁的 Shorts 區塊。以前：首頁略過 Shorts。現在（Y-SHORTS-SHELF #1193、DEF-YT-SHORTS-ROW #1197）：
  - 每個 Shorts 區塊佔 1 整列，畫前 5 張卡片。卡片是 2:3 的縮圖、標題、觀看次數，有徽章時畫在縮圖上。
  - 區塊照它在首頁回應中的位置，放在一般影片的列之間。
  - 上下鍵在列之間移動，Shorts 區塊算 1 列。左右鍵在區塊的卡片之間移動。
  - 按 Shorts 卡片，影片在展開卡播放，播完不接下一部。
- 觀看頁的頻道名稱。以前：從 Shorts 卡片開的觀看頁沒有頻道名稱。現在（DEF-YT-WATCH-CHANNEL #1195）：卡片沒有頻道名稱時，用觀看頁回應的名稱，按名稱可以開頻道頁。

### 內部與工具

- `tools/issue.py merge` 遇到 base 不是 main 的 PR 時停下，`--force` 也不略過（TD-MERGE-BASE-MAIN #1200）。
- Shorts 設計文件的位置說明改成照回應中的位置（DOC-SHORTS-DESIGN-ROW #1199）。

### 已知問題

- 未登入的 YouTube 首頁沒有影片，所以也沒有 Shorts 區塊。
- Shorts 區塊只顯示前 5 張，不能橫向捲動。
- Apple TV 的觀看狀態可能送不出去（`status=nouser`）。請重新執行 1 次 `omniplay login appletv`。結果仍是 `user=no` 時，觀看狀態不會送出（DEF-ATV-NOUSER）。
- Apple TV 不顯示字幕。
- `omniplay play` 的 Apple TV 網址只接受電影。影集從選片畫面播放。
- Windows 版播到片尾後跳轉，播放中止（DEF-WIN-SEEK-END）。
- Windows 版連續跳轉後影格停滯約 10 秒（#575）。

### 未驗證的項目

本版沒有實測這些項目，不擋出版：

- 在使用者的桌面上，全螢幕與最大化時拖動，視窗真的移動（#1187 驗收 3）。
- Windows 版的拖動與 Shorts 區塊，還沒有在 Windows 上實測。
- Apple TV 的觀看狀態回報與從「繼續觀看」接著播（#1179、#1181），等重新登入的結果。

## v0.27.0

播放中全螢幕或視窗最大化時，也可以按住影片畫面拖動視窗。

### 播放畫面

- 拖動視窗。以前：只有一般大小的視窗可以拖動，全螢幕與最大化時按住拖動沒有作用。現在（UX-FULLSCREEN-DRAG #1187）：
  - 視窗最大化時，按住影片畫面拖動，視窗先還原，再跟著游標移動。
  - 全螢幕時，按住影片畫面拖動，先離開全螢幕，再移動視窗。播放不中斷。拖到另一個螢幕後，不會自動回到全螢幕。
  - 放開左鍵後，在雙擊的時間內再按下，這次不拖動。這樣雙擊切換全螢幕時，不會誤拖視窗。
  - YouTube 展開卡也照這套規則。開始播放時選片畫面已經是全螢幕，而展開卡是卡片或最大化的大小時，不拖動。
- `docs/usage.md`：拖動規則與 Apple TV 登入訊息改成新寫法（DOC-USAGE-DRAG-ATV #1191）。

### 內部與工具

- `tools/headless.sh --stop` 沒有設 `NF_HEADLESS` 時回傳 1，不停共用的測試顯示（DEF-HEADLESS-STOP #1189）。

### 已知問題

- Apple TV 的觀看狀態可能送不出去（`status=nouser`）。請重新執行 1 次 `omniplay login appletv`。結果仍是 `user=no` 時，觀看狀態不會送出（DEF-ATV-NOUSER）。
- Apple TV 不顯示字幕。
- `omniplay play` 的 Apple TV 網址只接受電影。影集從選片畫面播放。
- YouTube 首頁的 Shorts 區塊還沒有（Y-SHORTS-SHELF）。
- Windows 版播到片尾後跳轉，播放中止（DEF-WIN-SEEK-END）。
- Windows 版連續跳轉後影格停滯約 10 秒（#575）。

### 未驗證的項目

本版沒有實測這些項目，不擋出版：

- 在使用者的桌面上，全螢幕與最大化時拖動，視窗真的移動（#1187 驗收 3）。無頭顯示只確認了程式送出移動要求。
- Windows 版的拖動：Windows 播放器共用同一套判定，行為一起改變，還沒有在 Windows 上實測（#1187）。
- YouTube 展開卡的拖動，只有 CI 的測試（#1187）。
- Apple TV 的觀看狀態回報與從「繼續觀看」接著播（#1179、#1181），等重新登入的結果。

## v0.26.0

Apple TV 的影片可以播放了。v0.25.0 播約 8 秒後影片停住的問題已修正。Apple TV 頁多了「繼續觀看」。選片畫面的 Page Up 與 Page Down 直接捲到列與列之間。

### Apple TV

- 播放。以前：播約 8 秒後，影片停在同 1 個畫面。現在：影片照常播放（DEF-MP4-MULTI-TRACK #1136、APPLETV-PLAY #1036）。影片檔同時有字幕軌時，程式只取要播的影片軌。
- 從頭播時，不加密的片頭接加密的正片，不再跳過約 10 秒（DEF-ATV-LEAD-SHIFT #1156）。
- 跳轉後先播的低解析度第 1 段，用正確的 key（DEF-ATV-SEEK-LOWRES #1155）。
- Apple TV 頁新增「繼續觀看」列（APPLETV-CONTINUE #1046、TD-ATV-UPNEXT-FIXTURE #1154）。只在 Apple TV 頁，不進合併模式的「繼續觀看」。
- 影集的「下一季」不再從一般季進到第 0 季（特別篇）。第 0 季只能手動選（DEF-SPECIALS-NEXT #1168）。
- 搜尋途中登入改變時，舊登入的結果不再寫進新的狀態（DEF-ATV-SEARCH-EPOCH #1144）。
- [待驗收] 播放時向服務回報觀看狀態，讓帳號的「繼續觀看」和網頁版一致（APPLETV-PROGRESS #1179）。見已知問題。
- [待驗收] 從「繼續觀看」開始時，從正片的位置接著播。以前早開始 1 段片頭的長度（DEF-ATV-RESUME-LEAD #1181）。
- [待驗收] 登入後多讀最多 20 秒的 cookie，等帳號的識別資料出現（DEF-ATV-NOUSER #1184）。登入成功的訊息多了 `user=yes` 或 `user=no`，`login appletv --check` 也印出。

### YouTube

- 首頁的捲動動畫中換頁，回來時重新對齊到列與列之間（DEF-YT-HALT-ALIGN #1150）。

### Disney+

- [待驗收] Windows 版在入口就停止：`login disney` 不開瀏覽器，畫面顯示「Windows 版還不支援 Disney+」（DEF-DSN-WIN-ENTRY #1060）。
- 格狀頁載入失敗時，顯示的文字和其他頁相同（DEF-DSN-GRID-TEXT #1157）。

### 選片畫面與共通

- 有列間對齊的頁面，Page Up 與 Page Down 直接捲到列與列之間，不再先捲過頭再往回（UX-PAGEKEY-ROW-SNAP #1141、UX-PAGEKEY-ROW-SNAP-FOLLOW #1149）。
- 在導覽列的設定檔按鈕上雙擊，視窗不再最大化（DEF-CSD-BAR-DOUBLE #1152）。
- `docs/usage.md`：逐格按鍵的方向改寫成不會讀反的寫法（DOC-FRAMESTEP-WORDING #1148）。

### 內部與工具

- 不是高風險的 Python 與文件任務，改由背景的 `claude -p` 在沙箱裡做（TD-SWE-CLAUDE-P #1138、TD-SWE-RUN-FOLLOWUP #1158）。
- 新增 `draft_run.py`，用 `claude -p` 寫 triage、測試報告、結構、技術債與需求的草稿（TD-DRAFT-CLAUDE-P #1139、TD-DRAFT-CLAUDE-P2 #1140）。
- qa-p 的結論只寫有指令輸出或截圖的項目（TD-QAP-EVIDENCE #1146）。
- `docs/usage.md` 列出 browse 腳本的動作，補 5 個缺口（TD-QAP-SCRIPT-DOC #1151、TD-QAP-SCRIPT-DOC2 #1174）。

### 已知問題

- Apple TV 的觀看狀態可能送不出去。v0.25.0 登入的資料缺少帳號的識別資料（`pldfltcid`），播放時 log 有 `status=nouser`。請重新執行 1 次 `omniplay login appletv`。結果仍是 `user=no` 時，觀看狀態不會送出，修正中（DEF-ATV-NOUSER）。
- Apple TV 不顯示字幕。
- `omniplay play` 的 Apple TV 網址只接受電影。影集從選片畫面播放。
- YouTube 首頁的 Shorts 區塊還沒有（Y-SHORTS-SHELF）。
- Windows 版播到片尾後跳轉，播放中止（DEF-WIN-SEEK-END）。
- Windows 版連續跳轉後影格停滯約 10 秒（#575）。

### 未驗證的項目

本版沒有實測這些項目，不擋出版：

- Apple TV 的觀看狀態回報與從「繼續觀看」接著播（#1179、#1181）。等重新登入的結果是 `user=yes` 後，qa 用 2 次 Apple TV 租約實測。
- Apple TV 登入後補讀 cookie（#1184），只有 CI 的測試。等使用者重新登入 1 次。
- Windows 版 Disney+ 的入口畫面（#1060），等 Windows 實機驗收。

## v0.25.0

YouTube 改在選片視窗的展開卡播放，取代 v0.24.0 的播放視窗。YouTube 多了頻道頁、左圖右文的首頁與續播。Apple TV 可以登入、看目錄與搜尋，但是電影播約 8 秒後影片會停住。

### YouTube

- 播放位置。以前：影片開在另一個視窗。現在：按卡片後，影片在同一個視窗的展開卡播放（Y-OVERLAY-PLAY #1008）。
  - 展開卡從按下的卡片放大。播放中可以捲動、換頁與選片。
  - 「展開」按鈕換成觀看頁，影片繼續播放。「最大化」讓影片填滿標題列以下的範圍。`F` 切換全螢幕。
  - `Esc` 每按 1 次只做 1 件事：關閉選單、離開全螢幕、離開最大化、關閉展開卡。`Q`、`Backspace` 與 × 結束播放。
  - 展開卡不記視窗大小。
- 展開卡的選單開著時，點展開卡外面只關閉選單（TD-OVERLAY-MENU-CLOSE #1015）。
- 新增頻道頁。按卡片、展開卡或觀看頁的頻道名稱進入。頁面有「影片」與「播放清單」2 個分頁（Y-CHANNEL #1011）。訂閱只顯示狀態，不送訂閱請求。
- 頻道頁切換分頁時，不再重複載入影片。播放清單的第 1 頁都濾掉時，自動載入下一頁（DEF-YT-CHANNEL-TABS #1021）。
- 首頁。以前：卡片格，上方有標籤列。現在：2 欄，左邊縮圖、右邊文字，標籤移到左邊導覽下面（Y-HOME-STYLE #1023）。捲動停在列與列之間。回應有頭像時顯示頻道頭像。
- 續播。已登入時從服務記的位置接著播。卡片顯示已看的進度條，展開卡顯示已看時間（Y-RESUME-POS #1010）。這次執行中播過的影片也從停止位置接著播。未登入時不寫本機紀錄。
- 頻道會員專屬影片。以前：清單照常顯示，點了才知道不能播。現在：預設隱藏（Y-MEMBERS-ONLY #1070）。
- 設定畫面可以選「變暗顯示」。影片標「會員專屬」，點了只顯示提示（UX-MEMBERS-DIM #1081）。
- 播放清單的「下一部」與自動接續會跳過會員專屬影片（Y-PLAYLIST-MEMBERS #1094）。
- 頻道首頁會員區塊的影片也算會員專屬（Y-MEMBERS-SHELF #1083）。

### Netflix

- 以前：服務要求重新登入時（205000），畫面顯示「無法取得影片資訊」。現在：當成登入失效，先在背景更新 1 次（DEF-NF-205000 #1054）。
- 播放中途登入失效時，先在背景更新 1 次。更新失敗時開重新登入畫面（DEF-NF-MIDPLAY-RELOGIN #1056）。
- 服務換發登入資料時，程式存下新的值，減少 205000（DEF-NF-COOKIE-ROTATE #1066）。
- 登出後，寫回與背景更新不再重新建立登入資料檔（DEF-NF-COOKIE-LOCK-FOLLOWUP #1089、DEF-NF-REFRESH-AFTER-LOGOUT #1097）。
- 1 次網路錯誤不再讓之後每次播放都失敗（DEF-NF-STICKY-NETWORK #1076）。

### Disney+

- Windows 版不再送 Linux 的 User-Agent（DEF-UA-PER-OS #1052，Apple TV 相同）。

### Apple TV

Apple TV 是新服務。**本版的 Apple TV 播放還不完整**：電影播約 8 秒後，影片停在同 1 個畫面（見已知問題）。

- `omniplay login appletv` 用專用瀏覽器登入（APPLETV-LOGIN #1035）。
- 選片畫面的首頁有 Apple TV 分區。沒有登入時，設定地區後也可以看目錄（APPLETV-CATALOG #1043）。
- [待驗收] 詳細頁有電影的播放鍵，以及影集的季與集清單（APPLETV-DETAIL #1044）。
- 影集詳細頁列出全部的集。以前只列第 1 頁（DEF-ATV-EPISODES-PAGE #1120）。
- 搜尋畫面有 Apple TV 的結果（APPLETV-SEARCH #1045）。
- 合併模式的搜尋篩選多了「Apple TV」。3 個服務的結果輪流排列（UX-MERGED-FILTER-ATV #1122）。
- 登出後，背景更新不再寫回登入資料檔。重新登入後可以再背景更新 1 次（DEF-ATV-REFRESH-FIXES #1109）。
- [待驗收] 播放路徑已合併，但是影片的加密分段還不能播放（APPLETV-PLAY #1036）。
- [待驗收] 授權請求失敗或逾時時，程式也送出釋放授權的請求（DEF-ATV-START-RELEASE #1062）。

### 選片畫面與共通

- 快轉與倒轉時，畫面兩側顯示跳了幾秒。連按時累加（UX-SEEK-FEEDBACK #1009）。
- 右鍵選單開著時，在外面按左鍵或右鍵只關閉選單。以前按右鍵會開新的選單（TD-MENU-OUTSIDE-CLICK #1018）。
- 視窗大小改變時，關閉右鍵選單（TD-MENU-CLOSE-ON-RESIZE #1027）。
- 視窗很矮時，設定畫面的關閉鍵與說明文字不再超出視窗（UX-SETTINGS-SHORT #1095）。
- 合併模式的首頁把「登入已失效」列放在上方，不用捲動就看得到（UX-EXPIRED-ROW-TOP #1067）。
- 登出後，失效列寫「<服務> 已登出。」，不再寫「背景更新失敗」。沒有登入檔時寫「<服務> 未登入。」（UX-RELOGIN-SKIP-TEXT #1117、UX-RELOGIN-SKIP-FOLLOWUP #1127）。

### 內部與工具

#### 播放核心與診斷

- CDM 支援多個 license session（TD-CDM-MULTISESSION #1031）。
- mp4 的 1 個 `traf` 有多個 `trun` 時，讀全部的樣本（DEF-MP4-MULTI-TRUN #1128）。
- Apple TV 的 key id 不在 license 時，改用播放清單的 key id（DEF-ATV-PLAYLIST-KID #1114）。
- Apple TV 加上 key id 的雜湊 log（DEF-ATV-KEY-DIAG #1096）。
- Apple TV 加上軌別與 `stsd` 的 log（DEF-ATV-KEY-DIAG2 #1106）。
- Apple TV 修正電影頁的請求 header（DEF-ATV-PAGE-PLAYABLES #1124）。
- YouTube 觀看頁的版面 log 加上焦點項目與矩形（TD-WATCH-LAYOUT-LOG #1003）。

#### 測試與清理

- 補 YouTube 會員專屬的測試（TD-YT-MEMBERS-TESTS #1078）。
- 修正 1 個不穩定的時間測試（TD-FLAKY-EVENTS-PARAMS #1038）。
- 刪除沒有使用的標籤列常數（TD-THEME-CHIP-CLEANUP #1039）。

#### 流程工具

- review 改用非互動的 `claude -p`（TD-REVIEW-CLAUDE-P #1034）。
- review 的 hook 只放行這次 PR 的判定（TD-REVIEW-GUARD-PR #1050）。
- API 剩餘金額不足時，`review_run.py` 不起程序（TD-REVIEW-RUN-BUDGET-FLOOR #1063）。
- `review_run.py` 修正金額格式並補測試（TD-REVIEW-RUN-BUDGET-NOTES #1071）。
- [待驗收] qa 的合併後實測改用 `claude -p`（TD-QA-CLAUDE-P #1048）。
- `qa_run.py` 比對執行檔的 commit，守門更嚴格（TD-QA-RUN-FIXES #1103）。
- `qa_run.py` 補說明與測試（TD-QA-RUN-NOTES #1118）。
- qa-p 可以用假的登入失效狀態看失效列（TD-QAP-FAKE-ENV #1130）。
- `patrol.py` 監看 qa-p 的名額（TD-PATROL-QAP #1091）。
- 2 個工具的共用部分移到 `claude_run.py`（TD-CLAUDE-RUN-SHARED #1092）。
- 新增 `cred_browser.py`，由 qa 開關登入的測試瀏覽器（TD-CRED-BROWSER #1049）。
- 租約工具支援 Apple TV（TD-LEASE-APPLETV #1006）。
- 套件換來源的 PR 算高風險（TD-PRQUEUE-DEP-SOURCE #1057）。
- watchdog 的逾時改成 240 秒（TD-WATCHDOG-TIMEOUT #1026）。

#### 文件與研究

- Apple TV 可行性研究（R-APPLETV #1024）。
- YouTube 首頁示意稿（Y-HOME-STYLE-MOCK #1012）。
- 限縮「需 lead」的範圍，新增 architect 角色（DOC-NEED-LEAD-SCOPE #1047）。
- `hooks.md` 寫出 coordinator 的例外（TD-HOOKS-DOC-COORD #1073）。
- 建置輸出改放 `/var/tmp`（DOC-BUILD-OUT-VARTMP #1084）。

### 已知問題

- Apple TV 的電影從頭播約 8 秒後，影片停在同 1 個畫面，聲音照常播。停止播放後 license 會釋放。修正中（DEF-MP4-MULTI-TRACK #1136）。
- Apple TV 第 1 版只支援電影的播放網址，不顯示字幕，也不回報觀看進度。
- Apple TV 的「繼續觀看」還沒有（APPLETV-CONTINUE）。
- YouTube 首頁的 Shorts 區塊還沒有（Y-SHORTS-SHELF）。
- Windows 版播到片尾後跳轉，播放中止（DEF-WIN-SEEK-END）。
- Windows 版連續跳轉後影格停滯約 10 秒（#575）。

## v0.24.0

YouTube 改在另一個視窗播放。選片視窗留在原地，內容與捲動位置不變。觀看頁的版面改成和網頁版相同。片中廣告播完後，正片接著播。

### YouTube 播放視窗

- 點影片後，播放開在另一個視窗（播放視窗）。選片視窗的頁面、捲動位置與焦點不變（Y-POPUP-PLAY）。播放中可以照常捲動、換頁、搜尋。
- 同時只有 1 個播放視窗。播放中再選另一部，換掉播放視窗的內容，不開第 2 個視窗。
- 播放視窗記住上次的大小，最大化時照最大化開啟。Wayland 只記大小。播放視窗的全螢幕不影響選片視窗。
- 關閉播放視窗只結束播放：標題列的 ×、`Alt`+`F4`、`Q`、`Backspace`。`Esc` 只關選單與退出全螢幕。選片視窗按 `Q` 或關閉時，2 個視窗一起關閉。
- 播放視窗有自己的標題列（最小化、最大化、關閉），沒有返回按鈕。進度條照章節分段，時間右邊顯示目前章節的標題（Y-POPUP-PLAY-UI）。
- 播放視窗建立失敗時，播放照關閉的流程結束，選片視窗顯示「無法開啟播放視窗」（TD-POPUP-WINDOW-FAIL）。
- Netflix 與 Disney+ 照舊在同一個視窗換成播放畫面。

### YouTube 觀看頁

- 版面照網頁版：左欄是播放器區、標題、頻道列、說明框、留言區，右欄是推薦清單（Y-WATCH-WEB-LAYOUT、Y-WATCH-WEB-DATA）。左右內距和首頁相同。
- 說明框預設收合約 3 行，用「更多」與「收起」切換。第 1 行是觀看次數、日期與 #標籤。
- 頻道列有頭像與訂閱數。訂閱按鈕只顯示狀態，不送訂閱請求。
- 留言區有排序、置頂標示與作者標籤。
- 章節只在進度條與說明框裡出現，不再另外列一份。之前章節清單會顯示 2 次（DEF-YT-WATCH-CLIP）。
- 按 #標籤，用標籤的文字搜尋 YouTube。播放視窗正在播同一部時，按說明裡的時間戳跳到那個時間（Y-WATCH-WEB-HOOKS）。
- 廣告播放中，說明與留言收起，標題後面加「（廣告後開始）」，時間戳不作用。
- 右欄的廣告面板與推薦清單裡的廣告項目不顯示，也不留空位（決定 248）。標題有「贊助」字樣的一般影片照常顯示（TD-YT-CATALOG-ADLIKE）。

### 廣告

- 片中廣告照原樣播放（Y-ADS-MIDROLL、Y-ADS-MIDROLL-BROWSE）。正片停在片中位置，廣告播完後從同一個位置接著播。選片畫面也一樣。
- 網頁頂端的橫幅廣告（ABOVE_FEED）不再讓正片在片中位置停止（Y-ADS-ABOVE-FEED、Y-ADS-ABOVE-FEED-2）。
- 廣告播放失敗時，播放停止並顯示訊息，不略過廣告（DEF-YT-AD-FAIL-SKIP）。
- 正片開始前收到清單外的影片時，停止播放（Y-ADS-UNLISTED）。使用者按了這個時段的略過以後收到的，丟掉並接著播正片（DEF-YT-SKIP-UNLISTED、DEF-YT-SKIP-UNLISTED-MID）。
- 開播前不再先搜尋清單外的廣告（TD-YT-UNLISTED-NOWAIT）。
- 暫停中按略過，正片維持暫停。片中位置的答案是停止時，正片停在這個位置（Y-ADS-2B-FOLLOW）。

### 修正

- YouTube 的字幕可以載入了。之前選字幕時顯示「字幕 … 載入失敗」（DEF-YT-SUBS-VTT）。
- 離開 YouTube 播放時，送出最後 1 次觀看紀錄（DEF-YT-STATS-EXIT）。之前用 `Q` 離開或 `yt-play` 時間到時沒有送。紀錄在背景送出，最多等 3 秒。

### 文件

- `docs/usage.md`：YouTube 播放視窗的按鍵與關閉方式（Y-POPUP-PLAY）。
- TLA+ 廣告規格對齊目前的程式：片中廣告、清單外廣告不先搜尋、略過的例外（FORMAL-ADS、FORMAL-ADS-MIDROLL、FORMAL-ADS-SYNC、FORMAL-ADS-NOWAIT）。

### 開發工具

- 廣告的 log 記下 ABOVE_FEED 項目判斷的原因（Y-ADS-ABOVE-FEED-LOG）。
- 選片畫面的 YouTube 假資料補上觀看頁的新欄位（TD-YT-FAKE-WATCH）。
- 修正 2 個不穩定的測試（TD-FLAKY-ADS-SEEK、TD-PATROL-REMOTE-FLAKY）。

### 已知問題

- YouTube 首頁的 Shorts 區塊還沒有（Y-SHORTS-SHELF）。
- Windows 版播到片尾後跳轉，播放中止（DEF-WIN-SEEK-END）。
- Windows 版連續跳轉後影格停滯約 10 秒（#575）。

### 未驗證的項目

本版沒有實測這些項目，不擋出版：

- 觀看頁在廣告中的畫面（「（廣告後開始）」、留言只剩標題列）與按時間戳跳過片中位置（Y-WATCH-WEB-HOOKS）。等版面 log 的任務（TD-WATCH-LAYOUT-LOG）合併後實測。
- 未登入時的片中廣告，與片中廣告接著播之後再播 60 s（Y-ADS-MIDROLL）。
- 播放視窗的 CPU 用量：目前 1 回合多 6.8%，在上限 15% 以內，還差 3 回合（Y-POPUP-PLAY）。
- 開播時間和 v0.23.0 的比較，要在低負載時重量（TD-YT-UNLISTED-NOWAIT）。
- 離開播放時的觀看紀錄與離開所需的時間（DEF-YT-STATS-EXIT）。
- 暫停中按略過後正片維持暫停（Y-ADS-2B-FOLLOW）。
- 出版後 qa 照 `docs/workflow/release.md` 的「出版驗收」驗 2 個 tar.gz：Arch 版在本機實播，Ubuntu 版在容器檢查。

## v0.23.0

YouTube 的片頭廣告可以播放了。廣告播完後，正片接著播。

### 廣告

- 片頭廣告照原樣播放（Y-ADS-PLAY-2B）。廣告播完後，正片接著播。不用設定環境變數，`OMNIPLAY_YT_ADS` 已拿掉。
- 廣告播放時，控制列顯示廣告標示。跳轉與選單的按鈕停用。服務給的時間到了以後，可略過的廣告顯示略過按鈕。
- 只有預測、沒有實際廣告的影片，直接播正片（Y-ADS-BREAKS、Y-ADS-BREAK-PARAMS）。之前這種影片有時回 HTTP 500，播放停止。
- 廣告的影片格式由播放器選（Y-ADS-AD-FORMAT）。之前有時收到 VP9 格式，顯示「格式不支援」。
- 廣告的串流用 `player` 回應裡的廣告資料，不另外送請求（Y-ADS-SLOT-CONFIG）。
- 片中的廣告位置照網頁的方式詢問，片頭不再詢問（Y-ADS-BREAK-PARAMS）。服務重取 `player` 後，新的片中位置也會詢問（TD-ADS-BREAK-KEYS）。詢問失敗時再試 1 次，再失敗就停止。

### Windows

- Netflix 的字幕清單接到播放畫面（X1-WIN-NF-SUBS-UI）。之前播放畫面沒有字幕可選。

### 文件

- `docs/usage.md`：`login netflix` 改成專用瀏覽器視窗的說明。Linux 的貼上 cookie 移到「`--paste`，只有 Linux」小段（DOC-USAGE-NF-LOGIN）。Windows 不支援 `--paste`（DOC-USAGE-WIN-LOGIN）。

### 開發工具

- SABR 請求與回應的結構 log，只記欄位、長度與雜湊前 8 碼，不記值（TD-SABR-REQ-LOG）。
- 看門狗也看 x1 的佇列（TD-PATROL-X1）。
- `tools/nflease.py` 的票也能發給 x1，1 次只有 1 張票（TD-NFLEASE-X1）。

### 已知問題

- 有實際片中廣告的影片，播到片中位置前停止，顯示「這部影片有片中廣告，播放器還不支援」（Y-ADS-MIDROLL）。
- YouTube 首頁的 Shorts 區塊還沒有（Y-SHORTS-SHELF）。
- Windows 版播到片尾後跳轉，播放中止（DEF-WIN-SEEK-END）。
- Windows 版連續跳轉後影格停滯約 10 秒（#575）。

### 未驗證的項目

本版沒有實測這些項目，不擋出版：

- Y-ADS-PLAY-2B 的選片畫面控制列（qa 合併後第 3 項）。
- Windows 的 X1-WIN-NF-SUBS-UI 實機驗收（驗收 3）。
- 出版後 qa 照 `docs/workflow/release.md` 的「出版驗收」驗 2 個 tar.gz：Arch 版在本機實播，Ubuntu 版在容器檢查。

## v0.22.0

YouTube 的瀏覽與播放更接近網頁版：首頁有分類標籤列，播放器開在一般視窗，快捷鍵和網頁版相同。選片視窗不用系統標題列，捲動有慣性。

### YouTube

- 首頁的分類標籤列（Y-HOME-CHIPS）：推薦影片上方 1 列標籤，可以左右捲，預設「全部」。選標籤後，下方的卡片換成那個分類，載入時先畫骨架。離開首頁再回來，選擇照舊。
- 視窗播放（Y-WINDOWED-PLAY）：點影片後，播放器開在一般視窗。用 `F`、雙擊或全螢幕按鈕切換全螢幕。`Esc` 只退出全螢幕。記住視窗的大小與位置（Wayland 只記大小）。
- 播放快捷鍵和網頁版相同（Y-HOTKEYS）：`J`、`L` 跳 10 秒，`0`～`9` 跳到 0%～90%，`Home`、`End`，暫停時 `,`、`.` 逐格，`Shift`+`,`、`Shift`+`.` 調速度，`Shift`+`N`、`Shift`+`P` 下一部與上一部。
- 觀看頁分區載入（Y-PROGRESSIVE-LOAD-WATCH）：標題與頻道先畫，說明、章節、推薦、留言各自先畫骨架。
- 首頁捲到底照常續載（DEF-YT-HOME-MORE）。之前第 4 次續載後停止，最後一列下面是空白。
- 續載不重送同一個 token（DEF-YT-CONT-REPEAT）。服務重複給舊的 token 時停止續載，不再一直加入同樣的卡片。
- 「播放清單」頁列出帳號的清單（DEF-YT-PLAYLISTS-LOCKUP）。之前是 0 個。合輯與短片清單這版不列。沒有清單時顯示「沒有播放清單」。
- 選片視窗播播放清單的影片，播完接著播下一部（DEF-YT-AUTOPLAY-BROWSE）。全螢幕中按 `Shift`+`N` 後取消或開始失敗時，回到選片畫面原本的視窗狀態。
- 卡片標題的缺字不再顯示方框（DEF-YT-TITLE-GLYPH）。
- browse 啟動時就在背景準備 YouTube 的輔助程序，第 1 次開 YouTube 比較快（TD-YT-YTBG-PREWARM）。
- cookie 失效後，播放的請求也不帶 cookie。續播時，位置還沒到開始位置前不送觀看時間（TD-YT-PLAY-DEAD）。

### 選片視窗

- 不用系統標題列（UX-CSD-TITLEBAR）：標題列的功能併進上方的導覽列。拖曳空白處移動視窗，雙擊最大化與還原，右端有最小化、最大化、關閉按鈕。邊緣照常可以調整大小。選片畫面按 `F` 切換全螢幕。
- 捲動（Y-SCROLL-PARITY、Y-SCROLL-MOMENTUM）：YouTube 各頁的捲動和 Netflix 的選片畫面相同。滾輪與觸控板放開後有慣性，到兩端柔和停下。
- `Page Up`、`Page Down`、`Home`、`End`（Y-BROWSE-PAGEKEYS）：捲動 1 個畫面的高度，或到第 1 列與已載入的最後 1 列。3 個服務都可以用。
- 離開全螢幕後的視窗大小記對了（DEF-WINDOW-FS-SIZE）。之前 XWayland 播放後選片視窗會變小，Netflix 全螢幕按 `Esc` 後記成全螢幕的大小。

### Windows

- 連續跳轉多次後播放中止（`0x80700016`）的修正（DEF-WIN-APPEND-QUOTA）。
- 切音軌時播放結束、暫停中切音軌再跳轉時畫面停住的修正（TD-WIN-SWITCH-AUDIO）。
- Netflix 的字幕清單（X1-WIN-NF-SUBS）：要求字幕時加上 `webvtt-lssdh-ios8`。

### 廣告

- 有實際片頭廣告的影片仍然不能播，會顯示提示（見「已知問題」）。
- 開發用的廣告階段（`OMNIPLAY_YT_ADS=1`）：開播前取廣告的格式（Y-ADS-REQ4），收到服務的重取要求時重新取 `player`（Y-ADS-RELOAD）。廣告階段失敗時，畫面顯示「這部影片有廣告，播放器還不支援廣告」，不顯示網路的提示。這些只在設定 `OMNIPLAY_YT_ADS=1` 時生效，廣告還不能播。
- `OMNIPLAY_YT_ABR` 可以分開開啟 SABR 請求的欄位，用來找出服務不送資料的原因（Y-ADS-REQ3B）。預設不送 f38，viewport 與 f72 只在設定時送。

### 開發工具

- TLA+ 規格：工作流（FORMAL-WORKFLOW）與播放器（FORMAL-PLAYER）。CI 用 TLC 檢查（TD-CI-TLC）。
- `tools/lowload.sh` 先等負載低再拿鎖，等待時不拿著鎖（TD-LOWLOAD-LOAD-FIRST）。
- `tools/nflease.py return` 在播放還在執行時不歸還租約（TD-NFLEASE-RETURN-CHECK）。
- 修正 2 個不穩定的測試（TD-FLAKY-WATCH-FIRST-FRAME、TD-FLAKY-YPLAY-TMP）。
- `docs/workflow/release.md` 加「版號」節（TD-VERSION-RULE）。

### 已知問題

- 有片頭廣告的 YouTube 影片還不能播，會顯示提示（Y-ADS-PLAY）。只有預測的影片照常播放。未登入時大多數影片有片頭廣告。
- YouTube 首頁的 Shorts 區塊還沒有（Y-SHORTS-SHELF）。
- Windows 版播到片尾後跳轉，播放中止（DEF-WIN-SEEK-END）。
- Windows 版連續跳轉後影格停滯約 10 秒（#575）。

### 未驗證的項目

本版沒有實測這些項目，不擋出版：

- Y-HOTKEYS、UX-CSD-TITLEBAR、Y-SCROLL-PARITY、Y-SCROLL-MOMENTUM、Y-BROWSE-PAGEKEYS、Y-PROGRESSIVE-LOAD-WATCH、TD-YT-YTBG-PREWARM 的 qa 驗收。
- Windows 的 DEF-WIN-APPEND-QUOTA、TD-WIN-SWITCH-AUDIO、X1-WIN-NF-SUBS 的實機驗收。
- 出版後 qa 照 `docs/workflow/release.md` 的「出版驗收」驗 2 個 tar.gz：Arch 版在本機實播，Ubuntu 版在容器檢查。

## v0.21.1

YouTube 不登入也能用：沒有 cookie 時，首頁、搜尋、播放照常可以用。3 個服務都可以用專用的瀏覽器登入，設定裡有帳號中心。

v0.21.0 沒有發布：它含 Y-ADS-REQ3，YouTube 影片都不能播。v0.21.1 撤回 Y-ADS-REQ3（DEF-YT-REVERT-855），其他內容和 v0.21.0 相同。

### YouTube

- 未登入模式（Y-ANON）：沒有 cookie 時，首頁、搜尋、播放照常可以用。訂閱與播放清單顯示「登入後可用」與「登入」按鈕。沒有 cookie 檔時不跑背景登入更新，不開瀏覽器。全新的訪客首頁只有提示，焦點在搜尋欄位。播過影片回到首頁時，重讀 1 次首頁。
- 登入失效（DEF-YT-RELOGIN）：cookie 過期時提示 `omniplay login youtube`，不當機。
- 續播（Y-RESUME）：從帳號的觀看位置繼續播。
- 播放清單接著播（Y-AUTOPLAY-NEXT）：播放清單裡的影片播完後，接著播下一部。推薦影片不自動播。
- 畫質選單（Y-QUALITY-MENU）：播放器選單可以手動選畫質。換畫質時從目前的位置接著播。
- 漸進式載入（Y-PROGRESSIVE-LOAD-GRID）：首頁、訂閱、播放清單、搜尋結果先畫骨架卡片，資料到一批畫一批。縮圖晚一點補上，版面不移動。
- 搜尋欄位在輸入法（fcitx5）開著時也收得到字（DEF-YT-SEARCH-IME）。
- 選片與播放的請求共用同一套標頭（TD-YT-REQ-UNIFY）。log 寫首頁與搜尋每一步的時間（TD-YT-LOAD-TIME）。

### 廣告

- 有實際片頭廣告的影片仍然不能播，會顯示提示（見「已知問題」）。
- 撤回開發用廣告階段（`OMNIPLAY_YT_ADS=1`）的請求修改 Y-ADS-REQ3（DEF-YT-REVERT-855）。這項修改讓服務不送影片的資料。

### 登入

- 用專用的瀏覽器登入（Y-LOGIN-BROWSER、NF-LOGIN-BROWSER、DSN-LOGIN-PROFILE）：
  - `omniplay login youtube`、`omniplay login netflix` 不加參數時，開專用的瀏覽器登入。5 分鐘內沒有登入時，結束碼 1。
  - Disney+ 的瀏覽器記住網頁的登入狀態。refresh token 失效時，先在背景試 1 次，網頁也要登入時才開視窗（DSN-LOGIN-REFRESH）。
- 帳號中心（UX-ACCOUNT-HUB、TD-LOGIN-LASTOK）：browse 的設定裡，每個服務 1 列，顯示登入狀態、上次確認的時間與 1 個按鈕（「登入」「登出」或「重新登入」）。「上次確認」是最後 1 次請求成功的時間，記錄檔只有服務 id 與時間。
- 沒有 Netflix 的登入資料時，browse 照常開啟，Netflix 的區塊顯示「登入」入口（DEF-NF-NO-LOGIN-EXIT）。之前一啟動就結束。

### 開發工具

- 看門狗：tab 已關閉時跳過（DEF-PATROL-PANE-GONE）。重開機後叫醒 idle 的角色（DEF-WATCHDOG-REBOOT）。
- `tools/sabr_req_fields.py` 印出 f1 子欄位與 FormatId 的數值（TD-SABR-REQ-FIELDS2、TD-SABR-REQ-FIELDS3）。
- AV1 解碼的小修正（TD-AV1-NITS）、格式與 clippy 清理（TD-FMT-CLEANUP）。

### 已知問題

- 有片頭廣告的 YouTube 影片還不能播，會顯示提示（Y-ADS-PLAY）。只有預測的影片照常播放。未登入時大多數影片有片頭廣告。
- YouTube 首頁的 Shorts 區塊還沒有（Y-SHORTS-SHELF）。
- Windows 版連續跳轉多次後播放中止（`0x80700016`，DEF-WIN-APPEND-QUOTA）。修正已完成，等實機驗收。
- Windows 版連續跳轉後影格停滯約 10 秒（#575）。

### 未驗證的項目

本版沒有實測這些項目，不擋出版：

- Y-ANON 第 2 次修正（播放時不跑背景更新）的 qa 驗收。
- Y-QUALITY-MENU、Y-PROGRESSIVE-LOAD-GRID、Y-RESUME 的 qa 驗收。
- 出版後 qa 照 `docs/workflow/release.md` 的「出版驗收」驗 2 個 tar.gz：Arch 版在本機實播，Ubuntu 版在容器檢查。

## v0.20.2

Linux 版第 1 次附 Arch 版的 tar.gz，CachyOS 等 Arch 系的發行版可以直接執行。YouTube 可以選 1080p 以上的畫質。

### Linux

- Release 附 2 個 Linux 的 tar.gz（DEF-RELEASE-ARCH）：
  - `omniplay-v0.20.2-x86_64-arch.tar.gz`：Arch 系的發行版用。要安裝 `ffmpeg` 與 `webkit2gtk-4.1`。
  - `omniplay-v0.20.2-x86_64-ubuntu.tar.gz`：Ubuntu 用。要安裝 libav 與 WebKitGTK 4.1。舊的檔名是 `-linux.tar.gz`。
- Release 共 5 個檔：2 個 tar.gz、Windows 的 exe 與 zip、`SHA256SUMS`。

### YouTube

- 畫質：格式加入 MP4 的 AV1（8 bit、不是 HDR）。同一個解析度有 H.264 時選 H.264。AV1 用 `libdav1d` 解碼，沒有時用 libav 內建的 `av1`。上限預設 1080，用 `--max-height` 可以提高（Y-FORMATS）。
- 選片請求和播放用同一套標頭與 `context`，`Authorization` 照網頁版的格式。log 寫服務回的 `loggedOut`，用來分辨是請求的問題還是 cookie 失效。只有 Shorts 的頁面算空頁，不算解析失敗（DEF-YT-CATALOG-AUTH）。
- 開發用的片頭廣告播放（`OMNIPLAY_YT_ADS=1`）：廣告階段傳輸失敗時，程式結束，結束碼 1，不再停住。log 寫每個分段的類別與 itag（DEF-YT-ADS-ROUTE）。

### 登入

- 登入用的專用瀏覽器設定檔共用模組（TD-LOGIN-BROWSER）。Disney+ 登入用的瀏覽器設定檔改到 `~/.config/omniplay/disney/browser/`。第 1 次用新的目錄時，網頁的登入狀態不會帶過來。

### 開發工具

- 看門狗的 `refill-local` 分開算 cargo 與 py 的名額。測試不讀真的狀態目錄（TD-PATROL-FOLLOWUP）。
- `tools/sabr_req_fields.py`：印出 SABR 請求的欄位樹，只印欄位編號、型別與長度（TD-SABR-REQ-FIELDS）。

### 已知問題

- YouTube 的 cookie 失效時，首頁沒有卡片，播放清單回 401。要重新貼上 cookie 才能看。用專用瀏覽器登入（Y-LOGIN-BROWSER）與未登入模式（Y-ANON）下一版以後才有。
- YouTube 分頁看不到搜尋欄位（DEF-YT-SEARCH-HIDDEN）。還在找重現的方法。
- YouTube 有實際廣告的影片不能播放（Y-ADS-PLAY）。只有預測的影片照常播放。
- Windows 版連續跳轉多次後播放中止（`0x80700016`，DEF-WIN-APPEND-QUOTA）。
- Windows 版連續跳轉後影格停滯約 10 秒（#575）。

### 未驗證的項目

本版沒有實測這些項目，不擋出版：

- YouTube 1440p、2160p 的 CPU 與掉格（REQ-YT-090 的 qa 實測）。AV1 是軟體解碼。
- Windows 版的修正由 win-lead 實機驗收。home 暫停中，恢復後做。
- 出版後 qa 照 `docs/workflow/release.md` 的「出版驗收」驗 2 個 tar.gz：Arch 版在本機實播，Ubuntu 版在容器檢查。

## v0.20.1

修正 v0.20.0 的 Linux 版不能播 YouTube 的問題：tar.gz 少了 `omniplay-ytbg`。

### Linux

- tar.gz 加入 `omniplay-ytbg`。`install.sh` 把它裝在 `omniplay` 旁邊，重複執行的結果相同。Arch Linux 的 CI 產物也加入這個檔（DEF-RELEASE-YTBG）。
- README 寫明執行時要有 WebKitGTK 4.1（DEF-RELEASE-YTBG）。

### YouTube

- 首頁與訂閱改讀網頁版的卡片格式 `lockupViewModel`。服務回 HTTP 錯誤時，log 寫狀態碼，不再寫成網路錯誤。空的頁面加提示「可以用搜尋找影片」（DEF-YT-HOME-EMPTY）。
- 廣告：有實際廣告的影片照舊停止，不播正片。log 寫廣告停止的原因。開發用的片頭廣告播放（`OMNIPLAY_YT_ADS=1`）把 SABR 的 context 回送給服務（DEF-YT-ADS-SABR-CTX）。
- log 記錄求解子行程的開始與結束（Y-JSC-WORKER-LOG）。

### 開發工具

- 看門狗：ready 的任務少於空的名額時提醒 pm。只認畫面最後 15 行中獨立的 `/login` 提示（TD-WATCHDOG-READY、DEF-PATROL-LOGIN-RE）。
- 修正 2 組不穩定的測試（DEF-FLAKY-YT-TESTS、DEF-FLAKY-DSN-WAIT）。

### 已知問題

- YouTube 有實際廣告的影片不能播放（Y-ADS-PLAY）。只有預測的影片照常播放。
- YouTube 首頁用真實帳號時仍然沒有卡片：服務把選片的請求當成未登入（`loggedOut=true`），播放不受影響。下一版修正（DEF-YT-CATALOG-AUTH）。
- YouTube 播放清單用真實帳號時回 401（DEF-YT-CATALOG-AUTH）。
- Linux 的 tar.gz 動態連結 Ubuntu 的 libav（`libavcodec.so.62`）。libav 版本不同的發行版（例如 `libavcodec.so.63`）啟動時停止，結束碼 127。下一版另附 Arch 版的 tar.gz（DEF-RELEASE-ARCH）。
- YouTube 分頁看不到搜尋欄位，上方列的右側空白。v0.20.0 起就有，下一版修正（DEF-YT-SEARCH-HIDDEN）。
- Windows 版連續跳轉多次後播放中止（`0x80700016`，DEF-WIN-APPEND-QUOTA）。
- Windows 版連續跳轉後影格停滯約 10 秒（#575）。

### 未驗證的項目

本版沒有實測這些項目，不擋出版：

- Windows 版的 v0.20.0 修正由 win-lead 實機驗收。home 暫停中，恢復後做。
- 出版後 qa 用 tar.gz 實測 YouTube 播放（`docs/workflow/release.md` 的「出版驗收」）。

## v0.20.0

可以看 YouTube：選片畫面、播放頁、播放與字幕（免費帳號）。選片畫面加合併模式，可以把 Netflix 與 Disney+ 合在一起看。Windows 版有選片畫面、打包、自動更新與 Netflix 登入。GitHub Release 從這一版起附 Windows 與 Linux 的檔案。

本版起持續出版（決定 203）：在 main 的 commit 直接打 tag，不出 rc。

### YouTube

- 登入與登出：`omniplay login youtube` 從標準輸入讀 Cookie 表頭，存成權限 0600 的檔。`omniplay logout youtube` 刪除這個檔（Y-LOGIN）。
- 播放：命令 `omniplay yt-play <影片 id>`。格式選 `avc1` 加 AAC，高度不超過 1080。媒體用 SABR 連線取得，播放統計照實際的播放位置回報（Y-PLAY、Y-PLAY-SABR、Y-PLAY-WIRE、DEF-YTBG-BINDINGS）。
- `n` 與 signature 在 rquickjs 沙箱執行整份播放器程式求解，結果依播放器版本快取（Y-JSC-EJS）。
- 求解程式在獨立的子行程執行。Linux 用 seccomp、landlock 與 rlimit 禁止這個子行程讀寫檔案、連網路、開新的行程（Y-JSC-ISOLATE）。
- 字幕：有 PO token 時，字幕選單列出影片的字幕軌，自動產生的字幕標「（自動產生）」。沒有 PO token 時只有「關閉」（Y-SUBS）。
- 用戶端資訊照網頁版送出（Y-CLIENT-INFO）。
- 跳轉後服務不再送資料、播放暫停的問題修正（DEF-YT-SEEK-SABR）。
- 廣告：只有預測、沒有實際廣告的影片照常播放（DEF-YT-AD-FORECAST）。有實際廣告的影片照舊停止，畫面顯示訊息，不播正片。片頭廣告的播放已有部分程式，預設不開啟（Y-ADS-PLAY）。
- 選片畫面：YouTube 是獨立的分頁，不進合併清單。首頁推薦、搜尋結果、訂閱、播放清單用格狀頁（Y-CATALOG、Y-UI）。
- 播放頁：章節、說明文字、推薦的其他影片、留言。留言預設收合，點開才載入，往下捲才載入下一頁（Y-CATALOG-NEXT、Y-UI-WATCH）。播放頁的播放鍵接上播放器（Y-UI-WATCH-PLAY）。

### 選片畫面

- 合併模式：首頁的「繼續觀看」合成 1 排，本機播放紀錄排前面，同類的排合併。「我的清單」與搜尋交錯排列，有「全部、Netflix、Disney+」篩選（UX-MERGED-HOME、UX-MERGED-LIST、TD-PLAY-HISTORY）。
- 設定畫面：從「設定檔」選單開啟，可以切換合併或拆開，預設合併（UX-MERGED-MODE）。
- 多服務的頁面（節目、電影等）在頁首加服務切換，一次顯示 1 個服務。切回來時保留已載入的內容與捲動位置（UX-NAV-SVC-SWITCH）。
- Netflix 新頁面：「最新熱門」（UX-NAV-NEW）、「按照語言瀏覽」（UX-NAV-LANG）。
- Disney+ 的「電影」「影集」改成格狀頁，上方有類型分頁（UX-NAV-DSN-GRID）。
- 卡片與主打區疊上片名圖（UX-CARD-ART）。
- 還沒上線的片有「提醒我」鈴鐺。主打區的鈴鐺照這部片的提醒狀態顯示（UX-REMIND、UX-REMIND-BILLBOARD）。
- 展開卡片與詳細頁可以評分（讚），寫入服務（UX-RATING-NF）。
- 合併模式的節目與電影頁：Netflix 的排與 Disney+ 的分頁交錯（UX-MERGED-PAGES）。
- Disney+ 詳細頁的版面照 Netflix：左欄中繼資料與簡介、右欄與「關於」區塊、類似影片（UX-DETAIL-DSN）。
- 視窗狀態記憶：一般、最大化、全螢幕，選片與播放畫面各自記住（UX-WINDOW-STATE）。

### 播放

- Netflix 有片頭時顯示「跳過片頭」，有前情提要時顯示「跳過前情提要」（UX-SKIP-NF、UX-SKIP-RECAP-NF、TD-NF-MANIFEST-LOG）。按鈕的顯示時機照網頁版的規則（UX-SKIP-WEB-RULES）。
- Disney+ 分段格式的 `EXT-X-MAP` 超過 16 個的片可以播放（DEF-DSN-EXTXMAP-LIMIT）。
- 播放引擎啟動失敗時，畫面的訊息照實際的原因寫，不一律寫成網路問題（DEF-PLAY-ERRMSG-CAUSE）。

### 登入

- 服務登入失效時，該服務的區塊上方顯示「登入已失效」列，附「重新登入」按鈕（UX-RELOGIN-VISIBLE）。
- `omniplay login disney` 的密碼登入修正：網頁版可以登入的密碼不再回 `wrong email or password`（DEF-DSN-PASSWORD-LOGIN）。
- Disney+ 本程序換新 token 時，browse 不再當成外部重新登入（TD-DSN-TOKEN-SELFWRITE）。重新登入的偵測修正競態（DEF-RELOGIN-POLL-RACE）。
- Netflix 播完回首頁的更新請求逐個區段解析，不能辨識的區段略過，不再整個失敗（DEF-HOME-UPDATEPAGE-2）。
- 卡片展開、details 回覆晚到、搜尋時遇到登入失效，開重新登入畫面。按取消後顯示固定的中文訊息（DEF-CARD-RELOGIN、DEF-CARD-RELOGIN-LATE、DEF-SEARCH-RELOGIN-MSG）。

### Windows

- 選片畫面、字幕與音軌切換（X1-windows-ui）。
- 打包成 zip，附 `demo` 資料夾。GitHub Release 附 `omniplay-windows-<版號>.exe`、zip 與 `SHA256SUMS`（X1-WIN-PKG、DEF-WIN-PKG-DEMO、X1-WIN-RELEASE-EXE）。安裝說明見 `docs/platforms/windows/install.md`（X1-WIN-INSTALL-DOC）。
- 自動更新：檢查新版並更新 `omniplay.exe`（X1-WIN-AUTOUPDATE）。版號跟著出版走，自動更新的版本比較認得 `-dev`（DEF-VERSION-SOURCE）。
- 雙擊執行時不開主控台視窗。沒有主控台時 log 寫到 `%LOCALAPPDATA%\omniplay\logs\omniplay.log`（DEF-WIN-CONSOLE）。
- Netflix 的音軌清單顯示真的名稱，可以切換音軌（X1-WIN-NF-AUDIO）。
- 跳轉時不重抓已緩衝的分段（DEF-WIN-SEEK-STALL）。
- 播放器修正（TD-WIN-PLAYER-FOLLOWUP）：
  - 播畢畫面上睡眠，不重取 license。
  - 最小化時照樣處理按鍵。
  - 播放視窗最小 640x360，放進螢幕的工作區。
- 播放的自動驗收：未加密測試片的入口與音訊統計 log（TD-WIN-PLAY-VERIFY）。
- `omniplay login netflix`：隱藏輸入 cookie，存到 `%APPDATA%`。Disney+ 與 YouTube 的登入在 Windows 版照舊不支援（X1-WIN-LOGIN）。安裝與使用說明一起更新（DOC-WIN-REFRESH）。

### Linux

- GitHub Release 附 `omniplay-v0.20.0-x86_64-linux.tar.gz`。執行檔動態連結 Ubuntu 的 libav，其他發行版要自己 build（TD-LINUX-PKG）。
- tar.gz 裡的 `install.sh` 安裝執行檔到 `~/.local/bin/omniplay`，並安裝桌面項目與圖示。不用 root（TD-LINUX-DESKTOP）。

### 開發工具

- CI 加 Arch Linux 容器的 release build（TD-CI-ARCH-BUILD）。dev profile 縮小 debug info（TD-DEV-PROFILE-SIZE）。
- repo 改名為 `omniplay-player/omniplay`，工具與文件跟著改（TD-ORG-PATHS）。
- 審查與合併的工具：platform-merge 角色、重審比對的警告、合併群組（TD-ROLES-PLATFORM-MERGE、TD-REREVIEW-WARN、TD-MERGE-GROUP、TD-AUTOFLOW-TOOLS、TD-AGENTCLOSE-FAILHEAD）。
- hook：heredoc 改白名單形狀，`rm` 與 `rmdir` 的檢查修正（TD-HOOK-GUARD-FOLLOWUP、TD-HOOK-GUARD-HERESTR、TD-HOOK-RM-VAR-FIX、TD-HOOK-RMDIR）。
- 待審佇列工具 `tools/pr_queue.py`，高風險路徑標記（TD-PR-QUEUE、TD-PR-QUEUE-RISK）。持續出版：`release.py publish` 等 CI 產物再附到 Release（TD-RELEASE-CONTINUOUS、TD-LINUX-PKG、DEF-RELEASE-GH-R）。
- 看門狗：systemd user timer 每 5 分鐘提醒閒置的負責角色。`merge:hold` 標籤的 PR 不提醒合併（TD-AUTOFLOW-WATCHDOG、DEF-WATCHDOG-HERDR-SOCK、TD-MERGE-HOLD）。
- CI 的 windows job 加 clippy（TD-CI-WIN-CLIPPY、DEF-MAIN-WIN-CLIPPY）。

### 已知問題

- YouTube 有實際廣告的影片不能播放（Y-ADS-PLAY）。只有預測的影片照常播放。
- Windows 版連續跳轉多次後播放中止（`0x80700016`，DEF-WIN-APPEND-QUOTA）。
- Windows 版連續跳轉後影格停滯約 10 秒（#575）。本版改了跳轉時的抓取，但沒有確認修好。

### 未驗證的項目

本版沒有實測這些項目，不擋出版：

- Windows 版播放中讓電腦睡眠再喚醒後恢復播放（X1-WIN-SLEEP-TEST）。要使用者給時段才做。
- Windows 版的本版修正（DEF-WIN-CONSOLE、X1-WIN-NF-AUDIO、X1-WIN-LOGIN、DEF-WIN-SEEK-STALL、TD-WIN-PLAYER-FOLLOWUP、TD-WIN-PLAY-VERIFY）由 win-lead 實機驗收。home 暫停中，恢復後做。

## v0.19.0

Netflix 有節目、電影頁與通知鈴。Disney+ 的登入換新改走 MyDisney，從首頁播放不再失敗。Windows 版可以播放 Netflix。

### 選片畫面

- 頂端列的節目、電影頁（Netflix）。頁首的類型選單照網頁版的類型清單，選類型後開類型頁（UX-NAV-GENRE）。
- 通知鈴（只有 Netflix）：頂端列的鈴顯示未讀數，打開後列出服務的通知（UX-NOTIFY）。
- 按預覽卡的展開鈕開詳細頁時，預覽卡從原位置放大成詳細頁。關閉時反向。Disney+ 用同一個介面（UX-DETAIL-ANIM）。

### 播放

- Disney+ 從首頁卡片播放不再出現 `[play] NoPlayback`（DEF-DSN-NOPLAYBACK）。
- Disney+ 的預設音軌照網頁版的規則選，不只看主播放清單的 `DEFAULT=YES`。命令列播放也印 `[disney] audio default` 的 log（DSN-AUDIO-PREF）。

### 登入

- Disney+ 用 `--from-browser` 取得的登入資料改用 MyDisney 換新。4xx 判成登入失效。5xx、429、網路錯誤保留登入資料。舊的登入資料照舊可以用，直到重新登入（DEF-DSN-IDENTITY-REFRESH）。
- Disney+ 換新失敗時，log 印 HTTP 狀態與錯誤碼，不印值（TD-DSN-REFRESH-LOG）。

### Windows

- Windows 版可以播放 Netflix：manifest、PlayReady license、進度回報與 license 釋放（X1-windows-play）。
- 本版的 GitHub Release 不附 Windows 檔案。Windows 檔案從 v0.20.0 起附上。

### 記錄

- Netflix 播完回首頁的更新請求失敗時，log 印錯誤種類（例如 `kind=parse:<欄位>`），不印回應內容（DEF-HOME-UPDATEPAGE）。
- 單一檔 WebVTT 字幕印 `X-TIMESTAMP-MAP` 表頭與前 3 句的開始時間，每個字幕檔 1 次，不印字幕文字（TD-VTT-TSMAP-LOG）。

### 開發工具

- hook 擋下參數裡有沒寫成 `${VAR:?}` 的變數的 `rm`，並回覆改寫方式（TD-HOOK-RM-VAR）。

### 已知問題

- Netflix 播完回首頁送的更新請求仍回錯誤（`kind=parse:modifiedPage.sections`）。這時畫面不動，本機更新的進度保留。修正另外排（DEF-HOME-UPDATEPAGE 第 2 步）。
- Disney+ 有些片因為 `EXT-X-MAP` 超過上限而不能播，v0.20.0 修正（DEF-DSN-EXTXMAP-LIMIT）。

### 未驗證的項目

本版沒有實測這些項目，不擋正式版：

- Disney+ 在 browse 執行中重新登入後播放（DEF-DSN-NOPLAYBACK）。rc 驗收時使用者的登入沒有成功，原因在使用者端，不是程式。從首頁播放已驗收。
- Disney+ 用新的登入資料換新 token 的流程（DEF-DSN-IDENTITY-REFRESH 第 1～5、7 點）。原因同上。第 6、8 點已驗收。
- Disney+ 預設音軌照設定檔語言選擇（`source=profile`）。rc 驗收時得到 `source=fallback`，判定依據是單元測試與 log 行（DSN-AUDIO-PREF）。
- 詳細頁轉場動畫的每格間隔（UX-DETAIL-ANIM 第 6 項）。rc 驗收時本機負載過高，不能判定，負載低時重測。其他項目已驗收。
- Windows 版播放中讓電腦睡眠再喚醒後恢復播放（X1-windows-play 驗收第 4 項）。讓電腦睡眠會中斷使用者，rc 驗收時沒有做，v0.20.0 補測（X1-WIN-SLEEP-TEST）。
- Windows 版的聲音。rc 驗收時靜音執行，這一版的 Windows 版沒有音訊統計，判定依據是時間軸前進。音訊統計加入後（TD-WIN-PLAY-VERIFY）在下一版驗證。

## v0.18.0

Netflix 詳細頁的演員、導演、編劇、類型與節目性質可以點，開人物頁或類型頁。

### 選片畫面

- Netflix 詳細頁的演員、導演、編劇可以點，開這個人的作品頁。類型與節目性質可以點，開類型頁。按 `Esc` 回到詳細頁。開頁失敗時留在詳細頁（UX-DETAIL-LINKS）。
- 類型頁的請求照網頁版送，類型與節目性質都開得起來（DEF-GENRE-CATEGORYID）。
- 詳細頁右欄與「關於」的節目性質只顯示服務標示可以顯示的項目，和網頁版相同（DEF-GENRE-CATEGORYID）。
- Disney+ 的名稱照舊，不能點。

### 已知問題

- 從類型頁回到上一頁時，log 寫的頁面名稱不對（`page=home back`），畫面正確。

## v0.17.0

Netflix 播完回首頁時，進度馬上更新。首頁照服務的事件更新。Windows 版的選片畫面與測試內容的播放。

### 選片畫面

- Netflix 播完回到首頁或詳細頁時，用本機的停止位置馬上更新這部片在首頁各排的進度條，並移到「請繼續觀賞」的第 1 位。看完的片進度條畫滿（UX-HOME-REFRESH）。
- Netflix 首頁照服務的事件更新：播完回來送 1 次更新請求，服務回新的排時換掉；服務指定的時間到了時整頁重讀。視窗取得焦點、閒置時不重讀（UX-HOME-REFRESH）。

### Windows

- `browse --fake` 的字型、DPI、視窗與輸入照 Linux 版（X1-WIN-UI-FAKE）。
- `browse --fake` 可以在另一個視窗播放 PlayReady 測試內容（X1-WIN-PLAY-TEST）。

### 開發工具

- roles 檔的 pane 值檢查長度與格式。壞的值改用預設值並警告，`issue.py` 與 `nflease.py` 不停在錯誤（TD-ROLES-FILE-HARDEN）。

### 已知問題

- Netflix 播完回首頁送的更新請求回錯誤，原因還在查（DEF-HOME-UPDATEPAGE）。這時畫面不動，本機更新的進度保留。

### 未驗證的項目

本版沒有實測這些項目，不擋正式版：

- Netflix 首頁的計時重讀。服務指定的時間約是載入後 12 小時，本版只用假資料。
- Windows 的部分只由 home 的 review 與 CI 確認，本版的 rc 沒有在 Windows 實機驗收。

## v0.16.0

詳細頁的集清單標示還沒上線的集，這些集不能播放。

### 選片畫面

- 集清單用網頁版的請求讀取，切換季只送 1 次。1 季超過 30 集時這一季改用舊的請求（DEF-EP-UNRELEASED）。
- 還沒上線的集排在最後，長度的位置改寫上線日或「即將上線」，沒有簡介與進度條。這些集按 `Enter` 或點選都不播放，右鍵與選單鍵不開選單（DEF-EP-UNRELEASED）。
- 播放鍵、自動換集、選集面板都跳過還沒上線的集。下一集還沒上線時，播完不倒數換集，控制列沒有下一集鈕（DEF-EP-UNRELEASED）。

### 未驗證的項目

本版沒有實測這些項目，不擋正式版：

- 集的片尾位置（決定 166）。只有單元測試通過，本版沒有播放 Netflix 的集。
- 集的「跳過片頭」。新的集清單請求沒有片頭位置，可能不出現。
- Disney+ 的集清單。

## v0.15.0

Netflix 卡片展開的種類文字照網頁版。

### 選片畫面

- Netflix 的影集在卡片展開的第 1 行寫「節目」，和網頁版相同。電影仍寫「電影」，Disney+ 的影集仍寫「影集」。首頁列名稱、詳細頁與播放器不變（UX-KIND-LABEL-NF）。

### 未驗證的項目

本版沒有實測這些項目，不擋正式版：

- Netflix 實際資料的卡片。文字只依服務與種類決定，不讀服務回傳的欄位。本版只用假資料。

## v0.14.0

Netflix 的片子可以加入與移出「我的清單」。Netflix 卡片展開的內容照網頁版。Windows 的工具與 hook 修正。

### 選片畫面

- Netflix 的詳細頁有「＋」，可以把片子加入或移出「我的清單」。首頁的清單排即時更新（UX-MYLIST-NF）。
- Netflix 卡片展開照網頁版：第 1 行是種類、分級、季數或片長，第 2 行是 3 個類型，沒有介紹。有進度的影集顯示目前的集與進度。資料來自展開時讀的詳細資料（UX-HOVERCARD-NF）。

### 開發工具

- CI 的 linux job 取完整的 git 歷史，2 個相容性測試不再略過。`patrol.py` 在 Windows 停用卡住測試的檢查並印出原因。hook 與 `nflease.py` 認 `NF_ROLES_FILE`（TD-WIN-TOOLFIX2）。
- hook 不再把 `gh` 的 repo 參數當成播放指令擋下。沒有 `headless.sh` 字首而真的執行播放器時仍然擋下（TD-HOOK-REPO-NAME）。

### 未驗證的項目

本版沒有實測這些項目，不擋正式版：

- Netflix 卡片展開用實際資料的結果。本版只用假資料。
- 預覽卡上的「我的清單」按鈕，與有 `trackId` 的片子。
- Windows 實機上執行 `patrol.py`、hook 與 `nflease.py`，與 PowerShell 的 here-string。

### 已知問題

- Netflix 卡片展開的種類文字寫「影集」，網頁版寫「節目」（UX-KIND-LABEL-NF，0.15.0）。
- hook 用 heredoc 寫檔時，內文同時有播放器名稱與 play 仍會擋下（TD-HOOK-GUARD-FOLLOWUP）。

## v0.13.0

Netflix 的設定檔切換改用網頁版的新路徑，重新登入後可以切換。詳細頁遇到登入失效時開重新登入畫面。直向滾輪 1 格捲得比較遠、比較快停下。Windows 上的工具、測試與 CI 修正。

### 選片畫面

- 直向滾輪 1 格：整頁 120 px，詳細頁 1 集的高度。從靜止轉 1 格很快停下，連續轉多格時最後 1 格之後也很快停下。滾輪不再慢慢滑停；觸控板與拖曳的撥動照舊（DEF-WHEEL-SLOW）。
- 詳細頁、搜尋遇到登入失效時，開重新登入畫面，不顯示原始錯誤。重新登入後回到原本的詳細頁，或重新搜尋（DEF-RELOGIN-DETAIL）。

### Netflix

- 設定檔切換改用網頁版的新路徑。v0.12.0 重新登入後切換一律 `HTTP 404`。切換後寫回服務給的 cookie（DEF-NF-PROFSW-PATH）。

### 開發工具

- CI 的 linux job 跑全部 Python 測試；windows job 加跑 Python 測試與 `cargo test`（TD-WIN-CI-IMPL）。
- Windows 上的 Python 工具與測試修正：編碼、`issue.py view` 改用 `--json`、workspace 與路徑、`release.py` 在 Windows 直接失敗、測試的略過與相容性（TD-WIN-TOOLFIX）。
- `tools/issue.py view` 在輸出不是終端機時也印出 issue 內文（TD-ISSUE-VIEW-BODY）。
- `tools/agent_tab.py` 在 Windows 的 cp950 環境用 UTF-8 呼叫 `herdr`（TD-AGENTTAB-CP950）。
- hook 的通知對象可以用設定指定。沒有設定時照舊通知 coordinator（TD-HOOKS-HOME-NOTIFY）。

### 未驗證的項目

本版沒有實測這些項目，不擋正式版：

- 重新登入畫面：選集與集清單的 `seasons`、`episodes`，與其他錯誤照舊。只有單元測試。
- 用真的 herdr 開 tab（TD-AGENTTAB-CP950）。
- hook 的 `ask_guard` 在 home 實送通知（和 `notify` 用同一個函式）。

### 已知問題

- 卡片展開遇到登入失效時不開重新登入畫面，只記 log。
- 搜尋的重新登入畫面按取消後，群組的訊息含原始錯誤字串。
- Netflix 設定檔 PIN（`profileLock`）的路徑沒有觀察，沒有改。

## v0.12.0

選片畫面的卡片展開後，顯示分級、長度或季數與類型。合併關卡加跑 debug 編譯的測試。

### 選片畫面

- 卡片展開後，按鈕下面顯示分級、電影的長度或影集的季數、類型（最多 3 個）。v0.10.0 只顯示「影集」或「電影」。每部片第 1 次展開時讀 1 次 `details`，同一部片不再讀，滑鼠只是經過時不讀。讀到前照原本的文字，版面不變（DEF-HOVERCARD-META）。

### 開發工具

- CI 的 linux job 加跑 debug 編譯的 `cargo test`。`tools/issue.py merge` 合併前檢查目前 head 的 linux check，沒有通過就不合併（TD-MERGE-DEBUG-TEST）。

### 未驗證的項目

本版沒有實測這些項目，不擋正式版：

- 卡片資訊用 Netflix 與 Disney+ 實際資料的結果。本版只用假資料。
- Disney+ 有類型時的畫法。假資料與 Disney+ 的 `details` 都沒有類型。
- 讀取失敗後，首頁重新載入前不再讀。只有單元測試。

### 已知問題

- Netflix 的卡片不顯示類型。類型只在較重的 `detail_more`，網頁版的類型來源等 NF-OBS-12E16 第 3 項。
- 首頁直向的滾輪捲動比網頁版慢（DEF-WHEEL-SLOW）。

## v0.11.0

Windows 版的探測模式可以向 Netflix 送 1 次 PlayReady license 請求。home 可以在本機的租約下執行。Windows 上的工具與 hook 處理中文、路徑與換行。季名照網頁版。

### 詳細頁

- Netflix 只有 1 季的影集，季名的位置寫片名，和網頁版相同。多季片用服務給的季名，沒有季名時才寫「第 N 季」（UX-DETAIL-WEBTEXT-NF）。

### Windows

- 探測模式取 manifest，再送 1 次 PlayReady license 請求。伺服器拒絕時不重試。收到 `CTRL_BREAK` 時先釋放 license 再結束（X1-WIN-T3P-PROBE）。
- 探測模式的 license 請求失敗時，錯誤訊息保留回應內文的前 2000 字，遮蔽在截斷之前（X1-WIN-T3P-ERRBODY）。
- home 用本機發的 1 次用的票執行播放，沒有租約時擋下（TD-NFLEASE-WIN）。

### 開發工具

- Windows 的 hook 會執行，沒有租約時擋下播放指令，cp950 的中文正確（DEF-WIN-HOOKS）。
- hook 把單獨的 CR 當成換行，檢查 git 的 alias、pager 與 `-O` 中的播放指令，Linux 也檢查 `test-hls`（TD-HOOKS-PS-EDGE）。
- `tools/issue.py` 擋 Windows 家目錄的完整路徑（TD-ISSUE-WINPATH），在 Windows 不設 `PYTHONUTF8` 也能讀寫中文（TD-ISSUE-UTF8）。
- 加 `.gitattributes`（`eol=lf`）。Windows 用 `core.autocrlf=true` checkout 時，測試不再因換行失敗（TD-GITATTRIBUTES）。
- `hero_logo_box` 測試在 Windows 通過（DEF-WIN-TEST-LOGO）。`progress_bar_left_button_only` 測試不再因機器而失敗（DEF-TEST-PROGRESSBAR）。

### 未驗證的項目

本版沒有實測這些項目，不擋正式版：

- 探測模式真的向 Netflix 送 license 請求與釋放 license（REQ-XPL-033 (5c)），在 X1-WIN-T3P。
- 2 台電腦之間的租約流程：有票時的播放、到期、收回，在 X1-WIN-T3P。
- REQ-XPL-033 (5d) 只有單元測試。
- 用 Netflix 帳號開單季影集的詳細頁，確認季名是片名（REQ-UX-013 的選做項目）。

### 已知問題

- Windows 版還不能播放服務的內容（X1-WIN-T1E 重做、X1-WIN-T3P 未完成）。
- 探測模式啟動後 0.1 秒內收到 `CTRL_BREAK` 時，系統直接結束程序。這時還沒有送請求。
- home 執行 `tools/agent_tab.py` 時有 cp950 解碼錯誤，tab 仍然開得成功（TD-AGENTTAB-CP950）。

## v0.10.0

Disney+ 集名列在看完後換成下一集。Windows 版播放失敗時在畫面上顯示錯誤。Windows 探測工具找到 SL3000 失敗的原因。

### Disney+

- 目前這一集看完後，集名列換成下一集，進度用該集的書籤。本季最後一集看完後，換成下一季第 1 集（DEF-EPISODE-ROW-STALE）。
- 使用說明更新 Disney+ 觀看進度的描述（TD-USAGE-DSN-PROGRESS）。

### Windows

- 播放要 CDM 的內容時，在畫面上顯示錯誤，按 `Esc` 回到選片畫面，程式不結束（UX-WIN-CDM-ERROR）。
- `mfplay` 的 SL3000 失敗（`0x8004B821`）原因：測試片的影像與聲音共用 1 把金鑰，license 要求 SL3000。`--no-audio` 時 SL3000 可以播出影像（X1-WIN-SL3000，home 實測）。

### 未驗證的項目

本版沒有實測這些項目，不擋正式版：

- UX-WIN-CDM-ERROR 的按鍵由程式注入，沒有用實體鍵盤與滑鼠操作。

### 已知問題

- 不帶參數的 `mfplay` 在 SL3000 加聲音時仍以 `0x8004B821` 結束。影像與聲音分開金鑰的做法在 X1-windows-play。
- Windows 版還不能播放服務的內容（X1-WIN-T1E 重做、X1-WIN-T3P 未完成）。
- Netflix 的季選單仍寫「第 N 季」（UX-DETAIL-WEBTEXT-NF）。

## v0.9.0

詳細頁的關閉鍵跟著內容捲動。Netflix 選集卡片的圖片都能顯示。Disney+ 詳細頁顯示目前這一集。

### 詳細頁

- 關閉鍵跟著內容捲動（UX-DETAIL-CLOSE-SCROLL）。

### Netflix

- 選集卡片的 WebP 圖片可以顯示。之前 1 部電影的 7 張卡片中有 3 張沒有圖片（DEF-COLLECTION-IMG）。

### Disney+

- 詳細頁的集名列顯示「第 N 季第 M 集：集名」與這一集的進度（DEF-DSN-EPISODE-ROW）。

### 未驗證的項目

本版沒有實測這些項目，不擋正式版：

- Disney+ 集清單各集的進度（DSN-PROGRESS-READ）。

### 已知問題

- Disney+ 在同一個詳細頁看完目前這一集後，集名列仍是舊的那一集（DEF-EPISODE-ROW-STALE，0.10.0）。
- Windows 的 `mfplay` 在 SL3000 播放失敗（`0x8004B821`），調查中（X1-WIN-SL3000）。
- Windows 版播放失敗時程式結束，不在畫面上顯示錯誤（UX-WIN-CDM-ERROR）。
- Netflix 的季選單仍寫「第 N 季」（UX-DETAIL-WEBTEXT-NF）。

## v0.8.0

詳細頁上方的大圖加高，鍵盤可以操作整個詳細頁。Disney+ 讀回觀看進度，詳細頁有預告。滾輪慣性中可以點選。第 1 版 Windows 建置。

### 詳細頁

- 大圖加高，片名、進度、按鈕疊在圖上。關閉鍵改成圓形 X（UX-DETAIL-HERO）。
- 鍵盤焦點框改成白色實線，粗 2，圓角跟著按鈕形狀（UX-DETAIL-FOCUS）。
- 類似影片卡片、選集卡片與季選單可以只用鍵盤操作。焦點移到看不到的卡片時，頁面會捲動（UX-DETAIL-KEYNAV）。

### 選片畫面

- 滾輪慣性還沒停時，按下不移動就放開算點擊：停止捲動，並開詳細頁或按下按鈕。拖曳與觸控板的慣性仍只停止捲動（DEF-FLING-CLICK）。

### Disney+

- 讀回觀看進度：播放鍵顯示「接續播放」並從書籤開始播放，首頁「繼續觀看」卡片有進度條（DSN-PROGRESS-READ）。
- 詳細頁有預告區塊（UX-TRAILER-DSN）。

### 播放租約

- `nflease.py run --service S` 時，omniplay 拒絕播放其他服務，印 `[play] refused`，不送 license 請求（DEF-LEASE-SVC-GUARD）。

### Windows

- 第 1 版 Windows 建置（`x86_64-pc-windows-msvc`）。設定檔放在 `%APPDATA%\omniplay`。要 CDM 的內容印 1 行錯誤後結束（X1-windows-build）。
- 探測工具 `mfplay`：Media Engine、PlayReady、DirectComposition。用 Microsoft 的公開測試內容在 SL2000 播出畫面與聲音（X1-windows-mfprobe）。

### 未驗證的項目

本版沒有實測這些項目，不擋正式版：

- 詳細頁上方的圓角像素數、有進度時片名下方的間距（UX-DETAIL-HERO）。
- 圓形關閉鍵沒有鍵盤焦點，照決定 145（UX-DETAIL-FOCUS）。
- 詳細頁卡片的滑鼠停留與點選、評分鍵（UX-DETAIL-KEYNAV）。
- Disney+ 集清單各集的進度（DSN-PROGRESS-READ）。

### 已知問題

- Disney+ 詳細頁的集名列沒有顯示「第 N 季第 M 集：集名」。播放與進度正確。修正在 0.9.0 候補（DEF-DSN-EPISODE-ROW）。
- Windows 的 `mfplay` 在 SL3000 播放失敗（`0x8004B821`）。winni 與 home 都會重現。調查中（X1-WIN-SL3000）。
- Windows 版播放失敗時程式結束，不在畫面上顯示錯誤（UX-WIN-CDM-ERROR）。
- Netflix 選集部分卡片沒有圖片。修正已進 main，在 0.9.0（DEF-COLLECTION-IMG）。
- Netflix 的季選單仍寫「第 N 季」（UX-DETAIL-WEBTEXT-NF）。

## v0.7.0

詳細頁照網頁版補齊：資料、類似影片、選集、預告清單、集的列與文字。加了右鍵選單。程式收到 SIGTERM 時會結束。Netflix 暫停很久後可以接續播放。

### 詳細頁

- 依網頁版補上以下內容（UX-DETAIL-FILL）：
  - 目前這一集與簡介。
  - 右欄的演員與類型。
  - 片名圖下方的進度條與「N 分鐘/M 分鐘」。
  - 按鈕的順序與樣式。
  - 分級原因。
- 集的列照網頁版的版面。拿掉播放鍵旁的操作提示，按鍵照舊有效（UX-DETAIL-EPROWS）。
- 影集的播放鍵只寫「播放」或「接續播放」，季與集寫在集名列。季選單用服務給的季名，沒有季名時寫「第 N 季」（UX-DETAIL-WEBTEXT）。
- 「類似影片」區塊：格狀 3 欄，卡片有縮圖、分級、年份與簡介。點卡片會開那部片的詳細頁（UX-DETAIL-SIMILAR）。
- 「《<系列名>》選集」區塊，以及演員後面的「更多」連結（UX-DETAIL-COLLECTION）。
- 「預告及更多資訊」區塊：點選才播預告，不自動播放（UX-TRAILER-BTN）。服務有多個預告時，全部列出（UX-TRAILER-LIST）。

### 選片畫面與播放畫面

- 右鍵選單：
  - 選片畫面與詳細頁：播放、詳細資料、我的清單、播放這一集（UX-CONTEXT-MENU-BROWSE）。
  - 播放畫面：播放／暫停、音軌與字幕、全螢幕、返回（UX-CONTEXT-MENU-PLAYER）。
  - 服務不支援的項目不顯示。
- 撥動捲動放開後，直接減速停在最近的卡片，不先超過再往回（UX-FLICK-SNAP）。

### Netflix

- 詳細頁讀分級原因、畫質標記、年份與季數（UX-DETAIL-FILL-NF）。
- 右欄的演員、類型、節目性質，以及「關於」的演員。電影的標籤寫「電影性質」。進度的總長和網頁版相同（DEF-DETAIL-RIGHTCOL-NF）。
- 類似影片和網頁版一樣是 25 張，電影的卡片顯示長度（DEF-SIMILAR-IDS）。
- 選集用網頁版的請求取同系列的作品（UX-DETAIL-COLLECTION-NF）。
- 預告：
  - 讀得到預告的 id（DEF-TRAILER-NOID）。
  - manifest 有影片軌，預告可以播放（DEF-TRAILER-MANIFEST）。
  - 不加密的預告不送 license。
- 暫停很久，license 與 CDN 網址過期後按播放：程式先釋放舊的 license，再重新取 manifest 與 license，從暫停的位置接續（DEF-PAUSE-EXPIRE）。

### 結束程序

- `browse` 收到 SIGTERM 後，在時限內結束（DEF-BROWSE-SIGTERM）。
- 播放中視窗縮小後收到 SIGTERM：先釋放 license，再結束（DEF-PLAY-SIGTERM-HIDDEN）。

### 未驗證的項目

本版沒有實測這些項目，不擋正式版：

- REQ-UX-075 的 3 項。
- NF-OBS-NEXT 第 59 項。
- REQ-UX-078 (6)：用帳號比對分級、原因、高畫質、年份、種類文字。
- 加密預告的 license 流程：實測的預告都沒有加密（UX-TRAILER-BTN review N1）。
- 預告 manifest 的位元率單位（DEF-TRAILER-MANIFEST）。
- 使用者桌面上的手感：撥動捲動停下的位置、右鍵選單（UX-FLICK-SNAP、UX-CONTEXT-MENU-BROWSE、UX-CONTEXT-MENU-PLAYER）。

### 已知問題

- Netflix 選集：部分卡片沒有圖片。qa 在 1 部電影的 7 張卡片中看到 3 張圖片失敗（`response is not a JPEG or PNG`）。triage 查根因中（DEF-COLLECTION-IMG）。
- Netflix 右欄：「節目性質」的個數比網頁版多。例如 omniplay 10 個，網頁版 2 個。交 triage 判斷。
- Netflix 的季選單仍寫「第 N 季」。網頁版的季名來源在觀察中（UX-DETAIL-WEBTEXT-NF）。

## v0.6.0

選片畫面、設定檔畫面的樣式照網頁版。捲動改成平滑、可以撥動，滾輪有慣性。播放鍵直接開始播放，有新的載入畫面。Netflix 首頁改用網頁版的請求。

### 選片畫面

- 首頁的樣式照網頁版：頂端列、排與卡片、「繼續觀看」的進度條、展開卡片、鍵盤焦點框（UX-STYLE-HOME）。設定檔畫面的樣式照網頁版（UX-STYLE-PROFILE）。
- 平滑捲動：整頁、排、按鍵移動焦點時，用動畫移到目標（UX-SMOOTH-SCROLL）。滑鼠滾輪也平滑捲動，整頁上下捲時轉完滾輪再滑一段（DEF-WHEEL-SMOOTH、DEF-WHEEL-INERTIA）。
- 按住拖曳可以撥動捲動，放開後依速度繼續滑一段（UX-FLICK-SCROLL）。
- 排預先載入下一批，捲到排尾不停頓（UX-ROW-PREFETCH）。換頁、切設定檔時，不再送還沒開始的排請求（TD-LOADER-STALE）。
- 卡片展開改成 200 ms、先快後慢（DEF-DIALOG-SPEED）。展開時下半部不再一頓一頓（DEF-CARD-HOVER-JANK）。展開中的點選不再穿到下面的海報（DEF-CARD-CLICK-THROUGH）。

### 播放

- 主打區的「播放」、展開卡片的 ▶ 與圖片直接開始播放，不先開詳細頁。播完回到首頁，焦點與捲動位置不變（DEF-PLAY-OPENS-DETAIL）。
- 沒有可以播放的集時，開詳細頁並顯示原因。卡片不再蓋住開始播放失敗的通知（DEF-PLAY-DIRECT-EDGES）。
- 開始播放時馬上換成播放畫面，只有轉圈圖示，拿掉「準備播放…」小方框。`Esc` 取消照舊（UX-LOADING）。
- 快轉時影片畫面不再先縮小（DEF-SEEK-SHRINK）。

### Netflix

- 首頁改用網頁版的 GraphQL 請求（Pinot），排和網頁版相同（TD-NF-HOME-PINOT、DEF-NF-PINOT-NOCACHE、DEF-NF-PINOT-GATE、DEF-NF-PINOT-FETCHMORE、TD-NF-FETCHMORE-ID）。
- 主打區推的是「季」時，播放與「更多資訊」對應所屬的影集。還沒上線的主打片只顯示「更多資訊」（DEF-BILLBOARD-UNAVAILABLE）。
- 開始播放時的預設音軌照網頁版的規則選（NF-AUDIO-PREF）。

### v0.5.0 的修正也在本版

- 從節目等頁面開詳細頁時，導覽列的反白正確（DEF-NAVBAR-HIGHLIGHT）。最大化時拖動影片不再還原視窗大小（DEF-BACK-SHRINK）。

### 文件

- `docs/usage.md`：預設音軌的已知限制（DOC-AUDIO-PREF-LIMIT）。

### 測試與工具

- 台灣用語轉換加預設關閉的詞對 log，只印詞對與次數（TD-SUB-TWTERMS-LOG）。

### 未驗證的項目

本版沒有實測，不擋正式版：

- 使用者桌面上的手感：平滑捲動、撥動捲動、滾輪的平滑與慣性、卡片展開的速度與流暢度（UX-SMOOTH-SCROLL、UX-FLICK-SCROLL、DEF-WHEEL-SMOOTH、DEF-WHEEL-INERTIA、DEF-DIALOG-SPEED、DEF-CARD-HOVER-JANK）。
- Netflix 主打區是季或還沒上線的片（DEF-BILLBOARD-UNAVAILABLE）：實測時沒有遇到。
- 載入畫面和網頁版的比較（UX-LOADING）。

### 已知問題

- Netflix 的預設音軌照服務端記住的語言。在 omniplay 換音軌只對這次播放有效，下次播放仍是原本的語言。要改預設語言，請在網頁版換（決定 128，DOC-AUDIO-PREF-LIMIT）。
- 播放中把視窗縮小後送 SIGTERM，程序不結束，license 會占住。0.7.0 修正（DEF-PLAY-SIGTERM-HIDDEN）。

## v0.5.0

選片畫面與播放流程照服務網頁版的版面與行為改版：頂端列與各頁面、主打區、卡片、詳細頁、我的清單、跳過片頭、播放速度。也加了字幕台灣用語、YouTube 播放的基礎元件。

### 選片畫面

- 頂端列：首頁、節目、電影等頁面，放不下的項目收進「瀏覽」選單。在頁面上按 `Esc` 留在這一頁（UX-NAV-BAR、UX-NAV-BAR2）。
- Disney+ 的節目、電影、我的清單頁面（UX-NAV-DSN）。Netflix 的我的清單頁面（UX-NAV-MY）。
- 首頁：主打區、排的左右箭頭、排名數字（UX-HOME）。
- 卡片：16:9 版面，排末露出下一張，滑鼠停留時展開（UX-CARD）。
- 詳細頁開在首頁上方，有播放鍵的文字與選集清單（UX-DETAILS）。
- 我的清單：加入與移除（UX-MYLIST）。
- 直向滾輪捲動整頁，不在排與排之間跳（DEF-BRW-VWHEEL）。
- 從節目等頁面開詳細頁時，導覽列的反白不再落在別的項目（DEF-NAVBAR-HIGHLIGHT）。
- 重新登入畫面開著時，按 `Q` 直接結束程式（DEF-RELOGIN-Q）。
- 服務停用時，啟動不送該服務的請求（TD-MSV-LAZY）。

### 播放

- 點卡片、播放、離開播放、換集的整段流程照網頁版（UX-PLAYFLOW）。電影播完停在播完畫面，有「返回瀏覽」（DEF-PLAY-END-MOVIE）。
- 控制列的樣式照網頁版（UX-STYLE-PLAYER）。進度列畫出已緩衝的部分（PLAY-BUFFER-BAR）。
- 跳過片頭（UX-SKIP）。播放速度，聲音保持音高（UX-SPEED）。
- 記住上次的音量（PLAY-VOLUME-REMEMBER）。換下一集時沿用目前的音軌語言（PLAY-NEXT-AUDIO）。換到下一集時的開始位置照網頁版（DEF-NEXT-START-POS）。
- 在影片畫面上按住左鍵拖動，可以移動視窗。最大化時不拖動（UX-WINDRAG、DEF-BACK-SHRINK）。
- Netflix 跳轉也用低解析度軌，暫停中跳轉後畫面回到原本的解析度（G6-SEEK-NFLOW）。
- 字幕是正體中文時，可以把大陸用語轉成台灣用語，字幕面板有開關（TD-SUB-TWTERMS）。字幕面板的「關閉」改成清單第 1 項（DEF-SUB-MENU-CLOSE-POS）。
- Netflix 結束播放時不擋住視窗關閉（TD-NF-FINISH-WAIT）。

### Disney+

- 觀看進度回報改成網頁用戶端的格式，v0.4.0 的 HTTP 400 已修正，「繼續觀看」會更新（DEF-DSN-PROGRESS-400）。
- 影集的集數不再都顯示 0（DEF-DSN-EPNUM）。
- `login disney --from-browser` 在本機檢查貼上的 token，格式不對時不送請求（TD-DSN-LOGIN-INPUT）。

### Netflix

- 搜尋改用網頁版現在的請求（DEF-NF-WEB-ORDER-SEARCH）。

### YouTube（基礎元件）

- SABR 請求與回應的解析（Y-SABR）、`base.js` 函式在沙箱中執行（Y-JSC）、用 WebKitGTK 取得 PO token 的輔助程序原型（Y-BGPROTO）。

### 安裝與介面

- 新的 icon，安裝桌面項目（BRAND-ORBIT）。
- 移除 `nfplay`、`nfview` 相容外殼，只安裝 `omniplay`（TD-ONEBIN-RMSHELL）。
- 顏色、字級、間距集中在 1 個檔案（TD-UI-THEME）。

### 文件

- `docs/usage.md` 4.5 節「還在觀看嗎」的條件改成「連續播放 3 集」（DOC-USAGE-STILL）。

### 測試與工具

- debug profile 的 UI 測試不再失敗（DEF-DEBUG-SHOT-TEST）。UI 腳本的事件不再晚 1 格處理（DEF-SCRIPT-TAP-REPAINT）。
- `browse --fake` 不再寫入真實的設定檔（DEF-FAKE-SERVICES-WRITE）。
- repo 公開：清除本機使用者名稱（TD-SCRUB-USERNAME），加 Windows 的 GitHub Actions（PUB-REPO）。

### 未驗證的項目

本版沒有實測，不擋正式版：

- 要使用者帳號的項目：YouTube 3 個任務的真實帳號播放（Y-SABR、Y-JSC、Y-BGPROTO），Disney+ 真實帳號的 `--from-browser` 輸入檢查（TD-DSN-LOGIN-INPUT），服務停用時的請求（TD-MSV-LAZY）。
- Disney+ 集的簡介（UX-DETAILS）：log 不印簡介，帳號畫面不能截圖。
- Disney+ 的字幕台灣用語與音量記憶（TD-SUB-TWTERMS、PLAY-VOLUME-REMEMBER）。Netflix 部分已驗證。
- 卡片上季數、集數、分鐘數的真實值（UX-CARD）。
- 使用者桌面上的手感：直向滾輪、拖動視窗、最大化時不拖動（DEF-BRW-VWHEEL、UX-WINDRAG、DEF-BACK-SHRINK）。

## v0.4.0

多服務：Disney+ 播放、2 個服務合併的選片畫面、設定檔選擇。程式改名為 omniplay，只有 1 個執行檔。

### 改名與安裝

- 程式改名為 `omniplay`。`omniplay` 不帶參數開啟選片畫面，`omniplay login <服務>` 登入，`omniplay play <網址或 id>` 依網址選服務播放（TD-RENAME-CRATE、TD-RENAME-CLI）。
- 只安裝 1 個執行檔。`nfview`、`nfplay` 改成相容外殼，轉給 `omniplay`（TD-ONEBIN-SPLIT、TD-ONEBIN-TOOLS）。
- 使用者環境變數改成 `OMNIPLAY_` 開頭，舊名稱仍可以用（TD-RENAME-CLI）。
- 資料目錄搬到 `~/.config/omniplay/` 與 `~/.local/share/omniplay/`，舊路徑留符號連結（TD-RENAME-DIRS）。
- 海報快取改到 `$XDG_CACHE_HOME/omniplay/posters/`。第 1 次開啟時海報重新下載。舊目錄 `~/.cache/nfview/posters/` 不刪除，可以自己刪除（DEF-POSTER-CACHE-PATH）。

### Disney+

- `omniplay login disney --from-browser`：在瀏覽器登入網頁版，複製 refresh token，貼到終端機（D1-LOGIN-BROWSER、D1-LOGIN-IDENTITY）。步驟見 `docs/usage.md` 2.1 節。
- Disney+ 的目錄、詳細頁、季與集、播放、license（D1-HLS、D1-CATALOG、D1-PLAY、D1-LOGIN）。
- 修正：播放清單有多個 `EXT-X-MAP` 的片不能播放（DEF-DSN-MULTIMAP）。1 個分段有多組 `moof` 時畫面一頓一頓、聲音比畫面快（DEF-DSN-MULTIMOOF）。部分影集判成電影（DEF-DSN-SHOWKIND）。網頁版 `/play/` 網址不能播放（DEF-DSN-DEEPLINK、DEF-DSN-MEDIA）。
- 服務回 429 時，顯示「服務暫時無法使用」，不刪除登入資料（TD-DSN-PLAY-NITS）。
- 觀看進度回報失敗時，播放不停止，不顯示「已停止播放」（DEF-DSN-PROGRESS）。

### 多服務的選片畫面

- 首頁依服務分區。一個服務慢時，其他服務先顯示（M1）。
- 搜尋同時查所有服務，結果依服務分組（M2）。
- 點選片子後，自動走該服務的播放與 license（M3）。
- 某個服務登入失效時，它的片子照樣列出。點選時開啟該服務的重新登入畫面（M5）。
- 可以從選片畫面拿掉一個服務，之後再加回（M6）。

### 設定檔

- 第 1 次開啟選片畫面時選擇設定檔，之後記住選擇。每個服務各自切換（P1、P2、D1-PROFILE）。
- 有 PIN 的設定檔用輸入框輸入，字元遮蔽，不寫進 log（P2）。
- Disney+ 的兒童模式與分級照設定檔的屬性（TD-DSN-KIDS）。
- 切換設定檔前送出的目錄請求，回應不存進快取（TD-NF-PRF-STALE）。

### 播放

- 控制列顯示片名與集名，有前後 10 秒鍵。視窗模式也自動隱藏。音軌與字幕合成 1 個面板（UX-BAR）。
- 選集面板、「下一集」按鈕、片尾倒數、連續 3 集後詢問「還在觀看嗎？」（UX-NEXT）。
- 換集時維持同一個視窗與全螢幕，不顯示詳細頁。先釋放這一集的 license，再請求下一集（DEF-UX-NEXT-TRANSITION）。
- 字幕面板項目多時可以捲動，每一項都選得到（DEF-SUB-MENU-SCROLL）。
- 選片畫面的橫向滾輪與 `Shift` 加滾輪可以左右捲動排（DEF-BRW-HWHEEL）。
- v0.3.1 的修正也在本版：播放畫面的「返回」按鈕（DEF-PLAY-BACK）、跳轉延遲（G6-SEEK-FIX2）、只用 Vulkan 降低記憶體（TD-PSS-VULKAN）。

### 修正

- CDM 收到格式不對的 service certificate 時，10 秒內回報錯誤，不卡住（DEF-CDM-CERT-BLOCK）。
- 公開測試內容播放時 CDM 進入 privacy mode、拿不到金鑰（DEF-CDM-PRIVACY）。
- `test-*` 指令播放失敗時以非 0 結束碼結束（DEF-TEST-EXIT）。
- `omniplay play` 的網址依 host 判斷服務。參數前後有空白時，錯誤訊息不印網址的帳號部分（DEF-PLAY-URL、DEF-PLAY-URL-WS）。
- 沒有取得 license 時，log 不印 `license released`（DEF-RELEASE-LOG）。
- 控制列不再每 5 ms 重畫（TD-BAR-REDRAW）。

### 文件

- `docs/usage.md`：Disney+ 登入步驟、換集的行為（D1-LOGIN-IDENTITY、DOC-USAGE-NEXT）。
- 研究文件：Disney+ 的可行性（D0）、Netflix 設定檔（P0）。

### 測試與工具

- 租約工具每個服務各自計算播放名額（M4）。
- 播放 hook 無法確定目標或服務時，一律要求租約（DEF-HOOK-SVC、DEF-HOOK-BACKTICK）。
- PSS 量測腳本結束時改送 SIGTERM（TD-PSS-SIGTERM）。
- 控制列與選單搬到獨立的檔案，行為不變（TD-UI-PLAYER-SPLIT）。多來源的資料結構（TD-MULTISRC）。
- 修正偶發失敗的設定檔測試（TD-P2-FLAKY）。

### 未通過驗收，待重做

- **Disney+ 密碼登入：** `omniplay login disney` 用密碼登入，服務回「帳密錯誤」（DEF-DSN-LOGIN、D1-LOGIN 驗收 2）。請改用 `--from-browser`。
- **和網頁版對照：** Netflix 首頁只有「繼續觀看」的列名和網頁版相同，其他列名與順序不同。6 個搜尋關鍵字的結果也和網頁版不同（REQ-MSV-001、010）。0.5.0 以後查原因（DEF-NF-WEB-ORDER）。Disney+ 的對照因網頁版可能是另一個設定檔，沒有結論。
- **要使用者帳號操作、本版沒有實測的項目（lead 決定 103）：**
  - 2 個服務的設定檔切換（REQ-PRF-013、REQ-PRF-020 後半、TD-NF-PRF-STALE）與 Disney+ 設定檔選單。
  - 兒童設定檔（TD-DSN-KIDS 第 3 項）。
  - 真實帳號的 PIN（REQ-PRF-015、016）。
  - 真實帳號的 `--from-browser` 登入（D1-LOGIN-BROWSER）。
  - 2 個真實設定檔各播 1 次（REQ-PRF-014）。

### 已知問題

- Disney+ 的觀看進度沒有更新：每次回報服務都回 HTTP 400（`invalid-payload`）。播放不受影響。原因調查中（DEF-DSN-PROGRESS-BODY）。
- 觸控板的橫向捲動沒有在實體裝置上確認（DEF-BRW-HWHEEL）。
- X11 下換集後離開全螢幕，視窗位置的還原沒有測試（DEF-UX-NEXT-TRANSITION）。

## v0.3.1

v0.3.0 的修正版：跳轉延遲、播放記憶體、播放畫面的返回按鈕。

### 播放

- 從選片畫面進入播放後，播放畫面左上角有「返回」按鈕，回到詳細頁（DEF-PLAY-BACK）。

### 效能

- 跳轉時第 1 個片段從 1.7～2.0 MB 降到 0.3～0.5 MB，跳轉後的第一個畫面比較快出現（G6-SEEK-FIX2）。
- 播放時只用 Vulkan，只載入開機顯示卡的驅動。公開測試內容播放的記憶體（PSS）從 313～327 MiB 降到 220～232 MiB（TD-PSS-VULKAN）。
- 自己設定 `VK_LOADER_DRIVERS_SELECT` 時，程式照使用者的設定，不改驅動的選擇（TD-PSS-VULKAN）。

### 測試與量測

- 跳轉時間的判定值改成扣掉測試內容主機的回應時間：`resume_ms - (v_ttfb - v_req)`。暫停中跳轉用 `frame_ms` 代替 `resume_ms`。上限 1000 ms 與 3000 ms 不變（`docs/requirements/player.md` 第 27 行）。

### v0.3.0 未通過項目的結果

- **REQ-BRW-062（從瀏覽播放的記憶體）：** 通過。PSS 220～231 MiB，CPU 27.2～27.8%。
- **G6-SEEK 跳轉時間（REQ-PLAY-020、021、023）：** 依新判定值通過。原始值有 3 筆超過 1000 ms（1139、1221、1336 ms），時間都在等測試內容主機回應。新判定值是 90.6、104.1、211.6 ms。

### 未通過驗收，待重做

- **和網頁版對照的項目：** REQ-BRW-002、003、010、012、020、021、030 本版仍沒有驗收。

### 已知問題

- 暫停中跳轉後，畫面停在 480p 的低解析度，繼續播放後才回到 1080p。0.5.0 修正（G6-SEEK-NFLOW）。
- Netflix 的跳轉不用低解析度軌，只受益於第 1 個片段變小。0.5.0 再評估（G6-SEEK-NFLOW）。
- E123 的「重試」按鈕仍只用模擬的 E123 驗收。

## v0.3.0

瀏覽 Netflix 的片庫，從瀏覽頁直接播放。

### 瀏覽

- `nfview browse` 開啟選片畫面：首頁各排、詳細頁、季與集、搜尋（B1、B3）。
- 海報下載後存在磁碟快取，記憶體有上限（B2）。
- 從詳細頁開始播放，播完或結束後回到詳細頁。回到詳細頁前先釋放 license（B3-PLAY）。
- 送出觀看進度。從「繼續觀看」的位置開始播放。看完的單集從頭播放（B4、B4-WIRE、B4-FIX）。
- 修正真實帳號的目錄讀取失敗、搜尋沒有結果、影集只有 1 季（DEF-CATALOG-SITE、DEF-SEARCH）。

### 播放

- 同時播放名額已滿（E123）時，畫面有「重試」按鈕。同一程序內重新取得 license，前一次的 license 只釋放 1 次（G7-RETRY、DEF-E123-MSG）。
- 切換音軌時，新音軌就緒前繼續播放舊音軌，畫面不再停住（TD-AUDIO-SWITCH-GAP、TD-SWITCH-END）。
- 字幕預設沒有底框，每行白字加 1 層黑色陰影。用 `--sub-bg-opacity <0-100>` 或 `NFVIEW_SUB_BG_OPACITY` 加底框（DEF-SUB-BG）。

### 修正

- 釋放 license 期間再按 Ctrl-C，程式等釋放完成才結束（DEF-NFVIEW-CTRLC2、DEF-BROWSE-CTRLC）。v0.2.0 的已知問題已修正。
- `nfplay` 播放中收到 SIGINT 時，license 照常釋放（DEF-RC2-SIGINT，v0.2.0-rc.3 已含）。
- 畫面上的錯誤訊息不寫服務名稱（DEF-BRAND-TEXT）。

### 文件

- 使用說明 `docs/usage.md`：安裝、登入、播放、瀏覽、字幕參數、重試、繼續觀看（DOC-USAGE、DOC-USAGE-2）。

### 測試與量測

- `tools/regress.sh` 一次跑完回歸測試（TD-REGRESS）。
- `tools/lowload.sh` 等系統負載降低後才量測（TD-LOADGATE）。
- 量測規則文件 `docs/workflow/measure.md`（DOC-MEASURE、DOC-MEASURE-2）。
- 修正 `tools/measure.sh` 在程序中途結束時的負值（DEF-MEASURE）、`test-seek` 的 `from=-`（DEF-SEEK-FROM）、偶發失敗的單元測試（DEF-FLAKY-ROW）。清掉 clippy 警告（TD-CLIPPY）。目錄請求可以注入網路錯誤（B-INJECT）。
- 研究文件：跳轉延遲 `docs/perf/seek.md`（TD-SEEK-LATENCY）、記憶體組成 `docs/perf/memory.md`（TD-PSS-BUDGET）。

### 未通過驗收，待重做

- **REQ-BRW-062（從瀏覽播放的記憶體）：** CPU 27.1% 通過。PSS 327 MiB，超過 300 MiB。單獨 `test-play` 也是 325～326 MiB，原因在播放器本身。v0.3.1 修正（TD-PSS-VULKAN）。
- **和網頁版對照的項目：** REQ-BRW-002、003、010、012、020、021、030 要求內容「和網頁版相同」。qa 沒有網頁版可以對照，這次沒有驗收。指令與畫面的輸出都正常。
- **G6-SEEK 跳轉時間（REQ-PLAY-020、021）：** v0.2.0 的未通過項目，本版沒有變。v0.3.1 修正（G6-SEEK-FIX2）。

### 已知問題

- E123 的「重試」按鈕只用模擬的 E123 驗收（`NFVIEW_FAKE_E123`，lead 決定 52）。真實的 E123 要另一台裝置占住名額，本版沒有測。

## v0.2.0

第一個正式版。v0.1.0 沒有出正式版，它的任務全部含在本版（`docs/releases/abandoned.md`）。

### 播放

- `nfview play <id 或網址>` 播放 Netflix 影片。最高 1080p。畫面經 CDM 解碼，依音訊時鐘同步（G3-VIDEO、G3-SYNC、G7-PLAY、G7-AV）。
- AAC 音訊輸出與音量控制（G2-AUDIO、G5）。
- 對齊影片與音訊的時間原點。開頭的 priming 樣本不播出（G7-AV）。
- 結束時 license 只釋放 1 次。關閉視窗、按 `Q`、Ctrl-C、SIGTERM、播完都會釋放（G7-PLAY、G7-NET、G7-NET2、G7-NET3）。
- license 與 MSL 請求有逾時（G7-NET、G7-PLAY）。

### 操作介面

- 控制列：播放與暫停、進度條、音量、全螢幕、字幕選單、音軌選單（G5、G6-UI）。
- 快捷鍵：空白鍵、`K`、`F`、`M`、`Esc`、方向鍵（G5、G6-UI）。
- 跳轉：拖動進度條、左右方向鍵（G6-INDEX、G6-SEEK、G6-UI）。
- 切換音軌。播放到片尾時停在最後一格畫面（G6-SEEK、G6-UI）。
- 網路中斷時重試 3 次，失敗後暫停並顯示訊息（G6-SEEK、G6-UI）。
- 錯誤訊息使用中文，寫明原因與動作。
- 同時播放名額已滿（E123）時，顯示訊息後結束，不取得 license。名額空出後重新執行，6.11 秒出現畫面（REQ-PLAY-080，rc.2 用真實帳號驗收）。

### 字幕

- WebVTT 字幕，支援中日韓字型（G4-SUBS、G4-RENDER）。
- 字型用 mmap 載入，記憶體少約 37 MiB（G4-FONTMEM）。
- 只預先下載可能用到的字幕，快取上限 8 條（G7-SUBS、G7-SUBS-FIX）。

### 修正

- `nfplay` 結束時的 SIGSEGV 與 use-after-free（DEF-EXIT-SEGV、DEF-CTRLC-UAF、DEF-CDM-EARLY-DESTROY）。
- X11 離開全螢幕時視窗下移 28 px（DEF-X11-FS-POS、TD-X11-FS-RAPID）。
- 開播前暫停時 CPU 偏高、字幕下載失敗時選單和畫面不一致、`--subs` 檔案大小上限、mp4 box 大小溢位（G5-FIX）。
- 跳轉與重試的多項修正（G6-SEEK-FIX、G6-UI-FIX、DEF-SEEK-FROM）。

### 測試與量測

- `NFVIEW_AUDIO_STATS=1` 印出音訊統計，用來驗收聲音（TD-AUDIO-STATS）。
- 控制列只在內容改變時重畫（TD-UI-REPAINT）。
- `nfview test-seek` 驗收跳轉時間（G6-SEEK）。

### 未通過驗收，待重做

- **G6-SEEK 跳轉時間（REQ-PLAY-020、021）：** 低負載（load < 4）重測時，目標在 fragment 開頭的 6 次中 3 次超過 1000 ms（1091、1262、1292 ms），716 秒的目標 2 次都超過。其他目標 14 次都 ≤ 3000 ms。效能條件（條件 12）2 回結果不一致。修正任務是 G6-SEEK-FIX2（v0.3.0）。
- **REQ-PLAY-101（Netflix 1080p 效能）：** 唯一一次量測是 load 16～19 時的 60 秒：`cpu_avg=44.6%`、`pss_avg=304MiB`，超過上限（CPU 40%、PSS 300 MiB）。高負載的結果不能判定，又等不到低負載，所以列為未通過。同一次播放丟棄 0 張畫面，同步 p95 2.2 ms。v0.2.0-rc.2 的 Netflix 播放量到 PSS 351 MiB（沒有經低負載量測，只記錄）。

### 已知問題

- 播放中按 Ctrl-C，在釋放 license 期間再按 1 次時，程式立刻結束，license 沒有釋放。之後播放可能出現 E123。v0.3.0 修正（DEF-NFVIEW-CTRLC2）。
- 搜尋與瀏覽頁不在本版。
