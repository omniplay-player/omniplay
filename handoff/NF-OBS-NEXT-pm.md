# pm：下一次 qa 的 Netflix 觀察要順便做的項目（2026-12-17）

下一次 qa 用 Netflix 帳號時（例如 0.5.0 rc 的 Netflix 段），順便做下面的項目。不另發租約。lead 安排時照這張表。

## 只開網頁，不播放

| # | 項目 | 來源 | 結果給誰 |
|---|---|---|---|
| 1 | 展開卡片的鈴鐺按鈕：用途與出現條件 | `handoff/USER-UX-HOVERCARD.md` lead 意見第 3 點 | sa（REQ-UX-004） |
| 2 | 展開卡片放大後的寬、高與位置，排的兩端怎麼處理 | 同上 | sa（REQ-UX-004、REQ-STY-005） |
| 3 | 沒有進度的片子，展開卡片顯示什麼 | 同上 | sa（REQ-UX-004） 2026-12-23 NF-OBS-12E16 做完（`docs/qa/NF-OBS-12E16.md`，決定 157）。 |
| 4 | 「本日台灣 Top 10」排：排的 `context` 與畫面上有沒有大的排名數字 | `handoff/USER-UX-HOMEDIFF.md` 第 7 項 | sa（REQ-UX-005），lead |
| 5 | 季選單的樣式與內容（用有 2 季以上的影集） | lead 決定 110 第 4 點、REQ-STY-007 | sa（REQ-UX-013、023） |
| 8 | 詳細頁集清單的列：相鄰 2 列之間有沒有分隔線。記錄每列的 `border-top`、`border-bottom`（粗細、顏色）或分隔元素的高度與顏色。1 季與多季的影集各記 1 部 | lead（USER-UX-DETAILDIFF 新項目 1，UX-OBS-3 沒有紀錄） | sa，寫進 REQ-STY-007 |
| 9 | 捲動的動畫時間：排的箭頭滑動 1 頁的時間、直向滾輪 1 格的捲動時間、直向滾輪 1 格的捲動量（px，lead 決定 129 加，2026-12-20）。不用播放 | REQ-UX-068（UX-SMOOTH-SCROLL、DEF-WHEEL-SMOOTH） | sa、designer（REQ-UX-068 的暫定值） 2026-12-23 NF-OBS-12E16 做完（`docs/qa/NF-OBS-12E16.md`，決定 157）。 |
| 12 | 還沒上線的集：網頁版詳細頁的選集清單怎麼顯示（顏色或透明度、上線日期的文字格式、能不能點選，點選時的反應）。集資料回應中 `availability` 的欄位名稱與型別。只記數值、欄位名稱與文字格式，不截圖，不點還沒上線的集。細項 12a～12f 照 `handoff/UX-UNRELEASED-sa.md`。12e 是 DEF-EP-UNRELEASED 的派工前提，先做 | `handoff/USER-UX-UNRELEASED.md`、REQ-UX-071（DEF-EP-UNRELEASED） | sa，lead 2026-12-23 NF-OBS-12E16 做完（`docs/qa/NF-OBS-12E16.md`，決定 157）。 |
| 13 | 同第 12 項，改用 Disney+ 網頁版：有沒有還沒上線的集，用哪個欄位判斷。用 Disney+ 帳號，不用 Netflix 租約，可以另外做 | 同上 | sa，lead 2026-12-24 使用者已在 9336 登入 Disney+，可以和第 68 項一起做。 2026-12-24 做完（`docs/qa/NF-OBS-DISNEY.md`，決定 173）：Disney+ 網頁版不列出還沒上線的集，結案。 |
| 17 | 展開卡片的 HD 標記：資料來自哪個請求（Falcor 的 `delivery`、GraphQL 的某個欄位，或展開時另外的請求），記錄請求的種類與欄位名稱、型別。不記值 | `wt/lead-build/hd-badge-sa.md`（REQ-STY-005） | lead，sa。找到來源後 pm 另開任務；要另加請求時由 lead 決定 |
| 27 | 首頁 Pinot 請求的結構（O6）：(1) `FetchMoreSections` 請求的 `variables` 全文，含 `imageParamsFor*` 的名稱與值。(2) 回應中 1 個區塊的結構：欄位名稱與 `__typename`，加上 cursor、`pageInfo`、`loggingData` 的欄位名稱。(3) `/browse` 內嵌快取中 1 個 `sections` 的鍵名，與 1 個 edge 的欄位名稱。(4) 「我的清單」排用區塊的哪個欄位或 listener 辨認。只記欄位名稱、數值常數與 `__typename`。`variables` 中有帳號 id 或 token 時，只記鍵名。2026-12-18 (4) 已做（`docs/qa/DEF-NF-PINOT-NOCACHE.md`）：型別欄位分不出「我的清單」排。第 27 項全部做完 | `wt/lead-build/pinot-o6-pm.md`（TD-NF-HOME-PINOT，issue #350） | lead，swe。結果和 swe 的推測不符時，pm 另登錄小任務。2026-12-18 qa 做了 (1)、(2)（`docs/qa/TD-NF-HOME-PINOT.md`），(3)、(4) 還沒做，是 DEF-NF-PINOT-NOCACHE 的前提。(3) 也比對帶參數的鍵名（例如 `sections(...)`） |
| 28 | Disney+ 的觀看進度（依 R-DSN-PROGRESS 縮小成 O1～O6）：請求與欄位已從開源程式找到，這項只確認欄位存在與意思。細項、要確認的事與預期值照 `docs/disney/research-progress.md` 第 5 節（PR #357）。O1～O4 不播放：O1 詳細頁 `getPage` 的 `actions[]`，O2 `containers[]` 的 `episodes` 容器，O3 集清單的 `getSeason` 與 `getUserState`，O4 首頁「繼續觀看」排的 `getSet`。O5、O6 要播放：從「繼續觀看」卡片播 1 次，30 秒內停止，確認 `mediaPayload` 的 `playhead` 與 `getUpNext`。lead 決定做 O5、O6，和第 21、30 項同一次 Disney+ 租約，播放只做 1 次，和第 30 項共用。只記端點名稱、欄位名稱、型別與「相同或不同」，不記值、片名、id。帳號中沒有看過一部分的影集時，先用 Disney+ 租約播 1 部 1 分鐘，再做 O1～O4 | `handoff/USER-DSN-PROGRESS-READ.md`、`wt/lead-build/dsnprog-obs-pm.md`（DSN-PROGRESS-READ） | sa（寫 REQ），lead。O1～O4 是 DSN-PROGRESS-READ 的派工前提 2026-12-24 OBS-BATCH-2 O5、O6 做完（`docs/qa/NF-OBS-BATCH2.md`，9df48511）。 |
| 32 | Netflix 設定檔選擇畫面與點設定檔的請求：(1) 選擇畫面的 `reactContext.models` 鍵名，與畫面上選擇畫面元素的 class 名稱（確認 PR #359 的判斷字串）。(2) 點設定檔時送的請求：CDP `Network.requestWillBeSent` 只記方法、路徑與 `operationName`，不記 header 與參數值。(3) 這個請求的回應有沒有 `Set-Cookie`，只記有沒有與 cookie 名稱，不記值。不播放，用下一次 Netflix 租約。點設定檔時選 omniplay 用的同一個設定檔。2026-12-18 已做（`docs/qa/DEF-NF-PINOT-NOCACHE.md`，63890533） | `wt/lead-build/pinot-gate-obs-pm.md`（DEF-NF-PINOT-NOCACHE，issue #354） | lead（決定修正的做法） |
| 33 | Netflix `/browse` 原始 HTML 中 Pinot 快取的位置：包含 `ROOT_QUERY` 的 `<script>` 開頭 80 個字元。只保留識別字與符號，字串值換成 `…`。用 CDP `Network.getResponseBody` 讀，HTML 不存檔。不播放，下一次 Netflix 租約。同一次租約，qa 也用 DEF-NF-PINOT-GATE 合併後的執行檔跑 `catalog home`，記錄它印的結構行。2026-12-18 已做（`docs/qa/DEF-NF-PINOT-GATE.md`）：(A) 成立 | `wt/lead-build/pinot-gate-next.md`（DEF-NF-PINOT-GATE） | lead（判斷 A 或 B，定修正做法） |
| 34 | Netflix `FetchMoreSections` 的 `extensions`：鍵名，與 `persistedQuery` 的 `id`、`version`（網頁程式的常數，可以記值）。另記請求本文有沒有 `query` 欄位（只記有或沒有）。用 CDP `Network.requestWillBeSent` 讀 `postData`。不記 `pageId`、cursor 與 header。不播放，下一次 Netflix 租約。2026-12-18 已做（`docs/qa/DEF-NF-PINOT-FETCHMORE.md`）：網頁版的 `id` 已換新值，version 相同 | qa `docs/qa/TD-NF-HOME-PINOT.md`「DEF-NF-PINOT-FETCHMORE：網頁版 `FetchMoreSections` 的常數」（42889484），lead 決定 122 | lead，swe（DEF-NF-PINOT-FETCHMORE） |
| 35 | Netflix 首頁排的順序（DEF-NF-PINOT-ORDER）：開首頁 1 次，捲動前讀。(1) 快取 `ROOT_QUERY` → `pinotBrowsePage(...)` → `sections(...)` 的 `edges` 前 5 個區塊：`__typename`、`displayString`、`node` 的 key 名稱（刪掉參數）。(2) 同一次載入，畫面上前 5 排的名稱。(3) 開頁到畫面出現的 GraphQL `operationName` 清單（依時間），每個記回應有沒有含 `sections` 的路徑。(4) 有讀區塊的查詢時，它的回應前 5 個區塊的 `__typename` 與 `displayString`。(5) 重開首頁 1 次，重做 (1)、(2)。細項與判讀表照 `docs/triage/DEF-NF-PINOT-ORDER.md` 第 4 節。不記 id、cursor、URL、cookie。不播放，不用 omniplay，下一次 Netflix 租約 | `docs/triage/DEF-NF-PINOT-ORDER.md` 第 4 節 | lead（決定修正），triage |
| 36 | Netflix 詳細頁的分級原因：分級旁的原因文字（例如「成癮物質」）在詳細頁的哪個回應、哪個欄位（只記 `__typename` 與欄位名稱，不記值）。沒有欄位時記「沒有」。不用播放 | `wt/lead-build/USER-DETAIL-FILL.md`（lead，2026-12-19） 第 6 項 | sa，lead（UX-DETAIL-FILL：有欄位才做） |
| 37 | Netflix 詳細頁的「高畫質」標記：資料在哪個回應、哪個欄位（只記欄位名稱）。另記同一頁的年份與「迷你影集」文字的欄位名稱。沒有欄位時記「沒有」。不用播放 | `wt/lead-build/USER-DETAIL-FILL.md`（lead，2026-12-19） 第 5 項，`docs/requirements/ux-style.md` 的 HD 資料來源 | sa，lead（UX-DETAIL-FILL：有欄位才做） |
| 38 | Netflix 詳細頁的鈴鐺按鈕：哪些片會顯示（還沒上線的片、已上線的片各看 1 部）、在按鈕列的位置。按 1 次再按 1 次還原，記錄送出的請求：網址路徑、`operationName`、本文的鍵名（不記值與 id）。和第 1 項一起做 | `wt/lead-build/USER-DETAIL-FILL.md`（lead，2026-12-19） 第 3 項 | sa，lead（鈴鐺另開任務，不在 UX-DETAIL-FILL） |
| 39 | Netflix 展開卡片與詳細頁的目前這一集：集名和集數重複時（例如集名就是「第 1 集」），網頁版怎麼顯示（照原樣重複、省略集名，或其他）。各記 1 部片的顯示文字格式，不記片名。沒有這種片時記「沒有找到」。triage 的步驟（`docs/triage/DEF-CARD-HOVER-JANK.md` 第 5 節）：(1) 找 1 部集名是「第 N 集」的影集，在「繼續觀看」排展開它的卡片，記下集名那 1 行；(2) 開同一部的詳細頁，記下集數清單中這 1 集的顯示文字。觀察後 sa 在 REQ-UX-006 補規則，觀察前不改程式。不用播放 | `wt/lead-build/triage-card-hover.md`（lead，2026-12-19）第 3 項，triage 第 5 節 | sa（REQ-UX-006），lead（DEF-CARD-HOVER-JANK 次要項） |
| 40 | Netflix 詳細頁的「《<系列名>》選集」與「更多類似內容」：電影與影集各開 1 部有選集的片。記錄 2 個區塊的位置與順序、每張卡片顯示的文字種類（集數、長度、年份等，不記片名）。資料在哪個回應：`operationName`、`__typename`、欄位名稱（不記值與 id）。開詳細頁時有沒有多送請求。沒有選集的片記「沒有這個區塊」。sa 補充（`handoff/DETAIL-MOVIE-sa.md`）：影集要看 1 部屬於系列的影集；選集的卡片多時是橫排捲動還是格狀排列；點選集的卡片開哪個畫面、送出哪些請求。不用播放 | `wt/lead-build/USER-DETAIL-MOVIE.md`（lead，2026-12-19） 第 2 項 | sa（REQ-UX-012），lead（UX-DETAIL-COLLECTION） |
| 41 | Netflix 詳細頁演員後面的「更多」連結：點了之後的行為（展開清單、捲到下方的區塊、開新頁或其他），會不會送請求（`operationName` 與本文鍵名）。另記右欄列幾位演員後才接「更多」（sa 補充）。不用播放 | `wt/lead-build/USER-DETAIL-MOVIE.md`（lead，2026-12-19） 第 1 項 | sa，lead（UX-DETAIL-COLLECTION） |
| 42 | Netflix 網頁版的 `GET /browse`：開首頁 1 次，從 `Network.requestWillBeSent` 與 `requestWillBeSentExtraInfo` 記 URL 的參數名稱、header 名稱（12 個 header 記值，清單見 6.3 節）、`cookie` 的名稱（只記名稱，依字母排序）、有沒有轉址（狀態碼與次數）。不記 cookie 的值、id、URL 中的 id。不播放 | `docs/triage/DEF-NF-PINOT-ORDER.md` 6.3 節第 1 項（triage，2026-12-19） | triage（DEF-NF-PINOT-ORDER，判讀照 6.3 節的表） |
| 43 | UA 的試驗（和第 29 項同一次租約）：只在測試瀏覽器（CDP 9336），同一個測試瀏覽器用 CDP `Network.setUserAgentOverride` 把 UA 設成 omniplay 的值（6.2 節），重開首頁，記快取的前 5 個區塊與畫面的前 5 排（記法同第 35 項）。做完一定要把 UA 改回原值，再開 1 次首頁，記同樣的項目。不播放 | `docs/triage/DEF-NF-PINOT-ORDER.md` 6.3 節第 2 項（triage，2026-12-19） | triage（DEF-NF-PINOT-ORDER，判讀照 6.3 節的表） |
| 44 | 同時比對：在第 43 項的前後 5 分鐘內，用 omniplay 讀 1 次首頁（指令同 2026-12-18 的 O1），記前 5 排的名稱與第 1 排的 `context`。和第 42、43 項用同一次租約 | `docs/triage/DEF-NF-PINOT-ORDER.md` 6.3 節第 3 項（triage，2026-12-19） | triage（DEF-NF-PINOT-ORDER，判讀照 6.3 節的表） |
| 48 | Netflix 詳細頁的集清單：選取的列與滑鼠停留的列的樣式（底色、外框、文字顏色的變化）。列的其他樣式已有紀錄（REQ-STY-007，`docs/qa/UX-OBS-3.md` 第 6 項），分隔線見第 8 項。不用播放，只點資訊區 | sa `wt/lead-build/detail-align-1220-sa.md`，2026-12-20（取代 lead 原本的範圍） | sa（REQ-STY-007），designer（UX-DETAIL-EPROWS；不擋派工） |
| 49 | Netflix 詳細頁的 `VideoDetailsModalSimilars`：persisted query 的 `id` 與 `version`（網頁程式的常數，可以記值），`variables` 的鍵名（不記值與 id）。開 1 部片的詳細頁，從 CDP `Network.requestWillBeSent` 讀 `postData`。不用播放 | ``wt/lead-build/detail-align-1220-sa-pm.md`，2026-12-20` 第 3 點 | lead（UX-DETAIL-SIMILAR 的派工前提） |
| 50 | Netflix 詳細頁「類似影片」卡片的圖片：網頁版點了是開詳細頁還是直接播放。不要點圖片（會開始播放），只記滑鼠停留時的提示、圖示與 `aria-label` | sa `wt/lead-build/detail-align-1220-sa.md`，2026-12-20 | sa（REQ-UX-012；觀察前照既有規則開詳細頁，不擋派工） |
| 51 | Netflix 首頁卡片展開的曲線：滑鼠停在 1 張海報上（不點），從開始展開到真正停下，每 10 ms 記卡片的寬度與不透明度，以及真正停下的時間。各記 2 張卡片 | lead 決定 131，`wt/lead-build/dialog-speed-131-sa-pm.md`，2026-12-20 | sa（REQ-UX-004），designer（DEF-DIALOG-SPEED；不擋派工） |
| 52 | Netflix 首頁與詳細視窗：點卡片各位置的行為（直接播放或開詳細視窗）。用 CDP 讀游標下的元素（`document.elementFromPoint` 最近的 `a` 的 `href` 形式：`/watch/<id>` 或 `?jbv=<id>`；`role`、`aria-label`、游標形狀）。位置：(a) 一般排的卡片，還沒展開；(b) 同 1 張卡片展開後的圖片／預告區、播放鍵、資訊區（片名、標籤列）、展開鍵；(c) 「繼續觀看」排的卡片，還沒展開與展開後，位置同 (a)、(b)；(d) 詳細視窗的上方圖片區、播放鍵、集的列（只記 `href` 或按鈕屬性）。判讀：`/watch/` 記「直接播放」，`?jbv=` 或展開鍵記「開詳細視窗」，其他記「不確定」。只有「不確定」的位置可以實點 1 次：先向 lead 申請租約（`tools/nflease.py`），10 秒內離開，確認 license 已釋放。各位置記 1 行（位置、判讀、依據），不記片名與 id。可以和第 48～51 項同一次做 | lead `wt/lead-build/click-play-1220-pm-qa.md`，2026-12-20（使用者：點了直接播放，不要中間顯示集數） | sa（REQ-BRW-020、REQ-UX-004），pm（UX-CLICK-PLAY 的前提） |
| 53 | Netflix 首頁主打區：主打片是還沒上線或不能播放的片時，網頁版主打區顯示哪些鍵與文字（例如「提醒我」、上線日期）。點主打區的鍵的結果：只點「更多資訊」與提醒鍵，不點播放。主打片可以播放時記「這次的主打片可以播放」。不播放 | lead `wt/lead-build/billboard-e100-pm-sa.md`，2026-12-20（qa `docs/qa/DEF-PLAY-OPENS-DETAIL.md` 00667230：主打片回 E100 時主打區仍顯示「播放」） | sa（REQ-UX-001、REQ-UX-082），pm（DEF-BILLBOARD-UNAVAILABLE 的前提） |
| 54 | Netflix 首頁主打區推的是「季」時（Pinot `promotedEntity` 是 `Season`）：記 `Season` 物件的鍵名與各子物件的 `__typename`（只記鍵名與型別，不記值與 id）。沒有主打季時記「這次的主打不是季」。同時確認 DEF-BILLBOARD-UNAVAILABLE（1d985d0f 以後）的 omniplay log：主打是季時有 `season mapped to show`，還沒上線時只有「更多資訊」（log `skipped kind=` 或 `not playable cause=`），E100 0 行（lead，2026-12-21）。不另發租約，不播放 | lead（DEF-BILLBOARD-UNAVAILABLE 派工，決定 134 b9fc158c，2026-12-20） | lead、swe（DEF-BILLBOARD-UNAVAILABLE 的季 → 影集參照；不擋派工） |
| 59 | Netflix 詳細頁和網頁版對照（UX-DETAIL-FILL-NF 合併後，a0eef046 以後的 omniplay）：同 1 部有分級原因與高畫質的影集，比對分級、原因、高畫質、年份、種類文字（REQ-UX-078 (6)）；目前這集那行的顯示文字格式（例如「第 N 季第 M 集：集名」）。只記格式與「相同或不同」，不記片名與 id。不播放 | pm（UX-DETAIL-FILL-NF 的 qa af908124 沒有對照網頁版，2026-12-21） | sa（REQ-UX-078、006），pm |
| 60 | Netflix 詳細視窗的 `DetailModal`（`POST /graphql`）：開 1 部影集與 1 部電影的詳細視窗（只點資訊區或展開鍵）。記 (1) `extensions.persistedQuery` 的 `id` 與 `version`；(2) `variables` 的鍵名與值（片的 id、固定的開關或字串照記，和登入或裝置有關的值只記型別）；(3) 和 `VideoDetailsModalSimilars`、`PreviewModalEpisodeSelector` 的先後順序，開 1 次送幾次；(4) 回應 `data.unifiedEntities[].promoVideo` 的鍵名與型別（確認 `id` 是數字）；(5) 請求標頭中和 `VideoDetailsModalSimilars` 不同的鍵名（不記值）。過濾 challenge、license 內容、cookie、token 的值。要 Netflix 租約與 9336 測試瀏覽器，lead 安排。不播放 | lead 決定 138，`wt/lead-build/trailer-noid-138-pm-qa.md`，2026-12-21 | lead（DEF-TRAILER-NOID 修正的前提） |
| 61 | Netflix 影集詳細視窗：換到第 2 季（或其他季）後，播放鍵的文字是否改變（例如仍寫目前看到的那一集，或改成所選季的第 1 集）。只記「改變或不變」與文字格式，不記片名與 id。不點播放鍵，不播放 | lead 決定 139 第 6 點，`wt/lead-build/collection-139-pm-qa.md`，2026-12-21（qa：UX-DETAIL-EPROWS 換季後播放鍵仍寫第 1 季第 1 集） | sa（REQ-UX-011），pm |
| 62 | Netflix `PreviewModalVideoTitleGroup`：照 `wt/lead-build/collection-139-pm-qa.md` 的 qa 段第 1～5 點，結果寫 `docs/qa/NF-OBS-TG139.md`。要 Netflix 租約與 9336 測試瀏覽器，lead 安排。不播放 | lead 決定 139，2026-12-21 | lead、design-213（UX-DETAIL-COLLECTION 第 2 段的前提） |
| 63 | Netflix `DetailModal` 的 `supplementalVideosList`：照 `wt/lead-build/noid-merged-pm-qa.md` 的 qa 段第 4 點（81697769、83162991 的 `edges` 個數、`edges[].node` 鍵名與型別、`pageInfo`、第 1 個 node 是否等於 `promoVideo.id`），結果寫 `docs/qa/NF-OBS-TL141.md`。要 Netflix 租約與 9336，lead 安排。不播放 | lead 決定 141，2026-12-21 | lead、design-215（UX-TRAILER-LIST 的 Netflix 資料） |
| 64 | Netflix 季名：照 `wt/lead-build/season-name-obs-qa.md` 第 1～4 點（1 季與多季影集的季選單文字、`PreviewModalEpisodeSelector` 季物件的鍵名與型別、`DetailModal` 有沒有季名的鍵），結果寫 `docs/qa/NF-OBS-SN143.md`。要 9336，不播放 | lead 決定 143，2026-12-21 | lead（UX-DETAIL-WEBTEXT-NF 的前提） |
| 65 | Netflix 詳細視窗的第 2 層：在詳細視窗點類似影片或選集卡片的資訊區（不點海報）開第 2 層時，暗色區底下是首頁還是上一層詳細視窗。文字記錄即可，不播放 | lead 決定 145 第 4 點，`wt/lead-build/qa-batch-1221.md` 第 6 項，2026-12-21（qa：omniplay 第 2 層底下是首頁） | lead、pm（網頁版底下是上一層時登錄缺陷） |
| 66 | Netflix 設定檔 PIN（`profileLock`）：網頁版切到有 PIN 的設定檔時，送哪個請求（路徑與參數鍵名）。和 `docs/qa/NF-OBS-PROFSW.md` 一樣，只記路徑與鍵名，不記 PIN、帳號 id 與登入資料。沒有設有 PIN 的設定檔時，記「無法觀察」，不改帳號設定 | lead `wt/lead-build/profsw-pm.md`，2026-12-23（DEF-NF-PROFSW-PATH 沒有改 `profileLock` 路徑） | lead，pm（路徑不同時另登錄缺陷）。不急 |
| 67 | Netflix 網頁版「最新熱門」頁與通知鈴的資料來源：開這 2 個時送哪些請求（請求名稱、persistedQuery id、變數的鍵名），回應的區塊結構（欄位名稱與 `__typename`）。只記名稱、鍵名與型別，不記帳號資料。不點卡片，不播放 | lead 決定 163 與補充（1b91c2a4、1d8d34cb，`wt/lead-build/links-163-pm-sa.md`，2026-12-24；觀察 `docs/qa/NF-OBS-LINKS.md` b1a78329）（NF-OBS-LINKS N 節沒有確定這 2 個的來源） | lead，sa。UX-NAV-NEW、UX-NOTIFY 的前提 2026-12-24 OBS-BATCH-1 做完（`docs/qa/NF-OBS-BATCH1.md`，963498d4）。 |
| 68 | Disney+ 網頁版（9336 的 profile，使用者已登入，2026-12-24）：NF-OBS-LINKS 的 Disney+ 部分。(L) 詳細頁的演員、導演、類型等名稱能不能點，點了開什麼頁、送哪個請求（名稱與鍵名）。(A) 詳細頁開啟與關閉的動畫（起點、終點、參考時間）。(N) 頂端列有哪些分類，對應的請求。只記名稱、鍵名與型別，不記帳號資料。不播放 | lead 決定 163 第 5 點（1b91c2a4） | lead，sa。UX-DETAIL-LINKS 的 Disney+ 部分、UX-DETAIL-ANIM 與 UX-NAV-GENRE 的 Disney+ 對齊 2026-12-24 做完（`docs/qa/NF-OBS-DISNEY.md`，決定 173）。電影詳細頁沒做完，併入第 70 項。 |
| 70 | Disney+ 網頁版（9336，已登入）的「電影」「影集」格狀頁：(1) 開頁、切換分頁、捲到底時送的請求名稱與鍵名（NF-OBS-DISNEY 沒有看到新的請求，`grid-pagination-spy` [不確定]）；(2) 格狀卡片的欄位名稱與型別；(3) 分頁的名稱與數量從哪個欄位來；(4) 第 68 項沒做完的電影詳細頁。只記名稱、鍵名與型別，不記帳號資料。不播放 | lead 決定 173（c7022a66，`wt/lead-build/disney-173-pm-sa.md`，2026-12-24；觀察 `docs/qa/NF-OBS-DISNEY.md` 6304f14f） 第 4 點 | lead，sa。UX-NAV-DSN-GRID 的前提 2026-12-24 OBS-BATCH-2 做完（`docs/qa/NF-OBS-BATCH2.md`，9df48511）。 |
| 71 | Netflix 評分（讚）的寫入：在展開卡片或詳細頁按 1 次「讚」，再按 1 次取消。記錄 (1) 按讚與取消各送的請求：路徑、`operationName`、persistedQuery 的 `id` 與 `version`、`variables` 的鍵名與值的型別（不記 id）；(2) 評分的選項（例如不喜歡、讚、超讚）各送什麼值；(3) 目前的評分在哪個回應的哪個欄位（只記欄位名稱與型別）。會改帳號資料：只用原本沒有評分的片，做完取消，確認評分還原。不播放 | pm（UX-RATING-NF 的前提：請求格式，2026-12-24） | lead（UX-RATING-NF 的做法），sa（REQ-UX-008） 2026-12-24 OBS-BATCH-1 做完並還原（不喜歡與超讚沒有實測）（`docs/qa/NF-OBS-BATCH1.md`，963498d4）。 |
| 72 | Netflix「依語言瀏覽」頁（`/browse/original-audio`，R-UXNAV O-5）：開頁時與改 3 個選擇（原音、配音或字幕；語言；排序）時送的請求名稱、persistedQuery `id`、`variables` 的鍵名；回應中格狀清單的欄位名稱與 `__typename`；選單的選項從哪個欄位來。只記名稱、鍵名與型別。不點卡片，不播放 | pm（UX-NAV-LANG 的前提，`docs/ux-flow/research-nav.md` O-5，2026-12-24） | lead（可不可行），sa（REQ-UX-060） 2026-12-24 OBS-BATCH-1 做完（`docs/qa/NF-OBS-BATCH1.md`，963498d4）。 |
| 73 | Netflix 首頁卡片的圖（R-UXNAV O-7）：首頁卡片圖請求的 `artworkType`、尺寸與 `features` 的值（網頁程式的常數），`topContentTypeBadge` 是否控制服務自製內容的角標（比對 1 張自製片與 1 張非自製片的卡片：有沒有角標，圖的參數差在哪裡）。只記參數名稱與常數，不截圖。不播放 | pm（UX-CARD-ART 的前提，`docs/ux-flow/research-nav.md` 第 2.3 節，2026-12-24） | lead，sa（REQ-UX-063、064） 2026-12-24 OBS-BATCH-1 做完（`docs/qa/NF-OBS-BATCH1.md`，963498d4）。 |
| 74 | Netflix 類型頁的 `GetGenreUnifiedEntityId`（persistedQuery `9a0eeda9-0276-4bf5-8325-104e2294fa33`）：從詳細頁點 1 個類型與 1 個節目性質（mood）。記錄 (1) `variables` 的鍵名與值的型別；(2) 回應 `data` 下到 `categoryId`（或對應欄位）的完整鍵路徑與型別、`__typename`；(3) 下一個 `GetBrowsePage` 的 `variables` 中用哪個值（只記鍵名，與「和 (2) 的值相同或不同」）。不記 id 的值以外的帳號資料。不播放 | pm（UX-DETAIL-LINKS v0.18.0-rc.1 FAIL：`genre category: field categoryId`，`wt/lead-build/qa-detail-links.md`，2026-12-24） | lead（DEF-GENRE-CATEGORYID 的前提，急）。2026-12-24 lead 已另發租約，qa 做 NF-OBS-GENREID（30 分鐘），不排進下面的批次 |
| 75 | Netflix 提醒與「我的片單」：找 1 部還沒上線、`queue.inQueue` 是 false 的片。按鈴鐺加入提醒，記錄回應的 `isInPlaylist` 與之後的 `inQueue`；再按 1 次取消，記錄同樣的項目。結束時 `inQueue` 是 true 時，用網頁版的「從我的片單移除」還原；提醒也要取消。只記布林值與鍵名，不記 id。不播放 | lead `wt/lead-build/obs-batch1-lead.md`，2026-12-24 第 1 點（OBS-BATCH-1 無法確定提醒會不會加入片單） | lead（UX-REMIND 的片單處理） 2026-12-24 第 3 批做完：加入提醒會加入片單，取消提醒不會移出；片單還沒還原，交 lead（`docs/qa/NF-OBS-BATCH3.md`，4dcffb71）。 |
| 76 | Netflix「依語言瀏覽」頁的選項：2 個選單的選項（原音、配音或字幕；語言）是不是在 `/browse/original-audio` 的原始 HTML 裡（用 CDP `Network.getResponseBody` 讀，HTML 不存檔）。不在時，記錄它在哪裡（哪個請求、`operationName` 或 Falcor 路徑、欄位名稱與型別）。只記名稱、鍵名與型別。不點卡片，不播放 | lead 決定 176（99493a06，`wt/lead-build/obs-batch1-176-pm-sa.md`，2026-12-24） 第 3 點 | lead，sa（REQ-UX-060 (3)），UX-NAV-LANG 2026-12-24 第 3 批做完：選項在原始 HTML 的內嵌 Falcor（`docs/qa/NF-OBS-BATCH3.md`，4dcffb71）。 |
| 77 | 片單還原：用 main 的 omniplay「我的清單」的移出，把第 1 批（UX-REMIND 請求）與第 3 批第 75 項加入片單的 2 部片移出。片的 id 與找回的方法照 `docs/qa/NF-OBS-BATCH1.md`、`docs/qa/NF-OBS-BATCH3.md`。不在網頁版另外操作。做完後用網頁版的「我的片單」確認 2 部都不在。不播放 | lead 決定 180（66138412，`wt/lead-build/obs-batch3-lead.md`，2026-12-24） | lead 2026-12-24 取消：lead 決定不移出（認不出是哪 2 部片）。 |

## 下一批（pm，2026-12-24）

lead 連續發租約。每批先做不播放的項目，再做要播放的項目。結果寫 `docs/qa/NF-OBS-<代號>.md`，交「結果給誰」欄的角色。

### 第 1 批：Netflix（1 次租約，9336 測試瀏覽器）

不播放（照順序）：

（第 74 項已由 NF-OBS-GENREID 先做，不在這一批。）

1. 第 67 項：「最新熱門」頁與通知鈴的資料來源。UX-NAV-NEW、UX-NOTIFY 的前提。
2. 第 72 項：「依語言瀏覽」頁的請求。UX-NAV-LANG 的前提。
3. 第 73 項：首頁卡片圖的參數與角標。UX-CARD-ART 的前提。
4. 第 71 項：評分的寫入。UX-RATING-NF 的前提。會改帳號資料，做完確認還原。

要播放（同一次租約，不播放的項目做完後）：

5. 第 15 項：片頭的位置與「跳過片頭」按鈕。UX-SKIP-NF 的前提。網頁版播 1 部有片頭的影集，到片頭結束，播完確認 license 已釋放。
6. 第 47 項（選做）：正片 manifest 的 `recommendedMedia.audioTrackId`。和第 5 項同一次播放。
7. DEF-HOME-UPDATEPAGE 第 2 步的前提：用 main（`5ffbeac2` 以後）的 omniplay 從首頁播 1 部 30 秒，按 `Esc` 回首頁，記 `page update ... kind=` 的值。選看完或沒開始的集，記錄播放前後的書籤。 2026-12-24 已先做（9159c43e，`result=unchanged`），這一批不用再做。

不在這一批：第 69 項（Q-VTT-TSMAP）等 TD-VTT-TSMAP-LOG 合併後，用 main 的 omniplay 播，排下一次租約。

第 1 批結果（2026-12-24，OBS-BATCH-1（`docs/qa/NF-OBS-BATCH1.md`，963498d4），租約 07:32 歸還）：第 67、71、72、73 項與 UX-REMIND 的請求做完；第 15 項部分完成；第 47 項沒做完。待 lead 判斷：UX-REMIND 那部片的片單狀態、第 15 項網頁播放改了《德魯納酒店》第 3 集的書籤（4367 秒 → 199 秒）與沒看到 license 釋放（下一次播放確認沒有 E123）。

### 第 2 批：Disney+（1 次 Disney+ 租約，9336 已登入）

不播放：

1. 第 70 項：「電影」「影集」格狀頁的請求與欄位，加上沒做完的電影詳細頁。UX-NAV-DSN-GRID 的前提。

要播放（每部 10 秒以內，每播完 1 部確認 license 已釋放）：

2. 第 30 項：預設音軌的 (b)、(c)。DSN-AUDIO-PREF 的前提（第 29 項 Netflix 部分已做）。
3. 第 28 項 O5、O6：從「繼續觀看」播 1 次，30 秒內停止。和第 30 項同一次租約（lead 決定）。
4. 第 21 項：卡片停留與詳細頁的自動預告。和第 30 項同一次租約。

### 第 3 批：Netflix（pm，2026-12-24，1 次租約）

不播放（9336 網頁版）：

1. 第 75 項：提醒會不會把片加入「我的片單」。做完確認片單與提醒都還原。
2. 第 76 項：「依語言瀏覽」頁的選項在哪裡。UX-NAV-LANG 的選項位置。

要播放（main 的 omniplay，不是網頁版）：

3. 第 69 項：Q-VTT-TSMAP。播 1 部有 `webvtt-lssdh-ios8` 字幕的片 30 秒以內，開字幕。log 的 `[subs] tsmap` 與 `[subs] cue` 記錄表頭的值與前 3 句的開始時間，再記字幕出現時間和畫面對話的差（秒）。只選沒有進度的集，先記錄書籤，播完確認 license 已釋放。
4. 同一次播放順便看：播完回首頁時 log 有 `page update ... result=error` 就記 `kind=`（DEF-HOME-UPDATEPAGE）；開始前確認沒有 E123。

不在這一批：第 15、47 項等 TD-NF-MANIFEST-LOG 合併後，用 main 的 omniplay 播。

第 3 批結果（2026-12-24（`docs/qa/NF-OBS-BATCH3.md`，4dcffb71），租約 08:29 歸還）：第 69、75、76 項做完，沒有 E123，license 已釋放。待 lead：第 75 項那部片還在「我的片單」。

### 下一次 Netflix 網頁觀察

- 第 77 項：取消（lead 決定不移出，認不出是哪 2 部片）。
- 第 75、76 項與 E123 的確認已在第 3 批做完（4dcffb71）。

第 2 批結果（2026-12-24，OBS-BATCH-2（`docs/qa/NF-OBS-BATCH2.md`，9df48511），租約 07:55 歸還）：第 70、21、30 項與第 28 項 O5、O6 做完。副作用交 lead：第 30 項 (c) 改了設定檔的 `playbackLanguage`，07:53 已改回；共播放 10 次，3 部原本沒有進度的電影現在有 10～20 秒的進度，離開播放頁沒有看到 license 釋放的請求（之後的播放都成功）。

### Disney+ 詳細頁（UX-DETAIL-DSN，2026-12-24）

Disney+ 網頁版（9336 測試瀏覽器，使用者已登入）。不播放。用 Disney+ 租約（向 lead 申請）。結果寫 `docs/qa/NF-OBS-DSN-DETAIL.md`，交 sa（REQ-UX-092～095 補格式）與 lead（第 80 項，決定 74）。觀察項目照 `docs/requirements/ux-flow.md` 第 3.1 節末。

| # | 項目 | 來源 | 結果給誰 |
|---|---|---|---|
| 78 | 電影與影集各 1 部的詳細頁 `getPage` 回應：`releaseYearRange.startYear` 的型別、`metastringParts.audioVisual` 的結構與值、`ratingInfo.advisories[]` 的項目結構、`details` 容器 `credits[]` 的 `heading` 與順序、上映日期的欄位名稱。只記鍵名、型別與標記類的值（畫質標記、`heading`），不記片名以外的帳號資料 | ux-flow 第 3.1 節觀察項目 (1)，REQ-UX-092、093 | sa 2026-12-24 做完（`docs/qa/NF-OBS-DSN-DETAIL.md`，321e590c）：電影完成；影集 3 部被設定檔限制（`restriction`，沒有容器），`credits[]` 與 `standard_art` 沒有觀察到，補觀察要 lead 決定（換設定檔）。 |
| 79 | 同 1 部電影：`getPage` 回應中 `style.name` 是 `standard_art` 的容器，`items[]` 是否已有卡片（記數量）。沒有卡片時，網頁版捲到這一區送的請求：路徑、方法、`operationName` 或路徑中的種類名稱，只記鍵名。不點卡片的海報 | ux-flow 第 3.1 節觀察項目 (2)，REQ-UX-094 | sa，lead（要用新的請求種類時） 2026-12-24 做完（電影）：`standard_art` 在 `getPage` 已有 8 張，捲動不送請求。影集未觀察。 |
| 80 | 加入片單的請求：找 1 部 `personalization.userState.inWatchlist` 是 false 的片，按 `add-to-watchlist-button` 加入，再按 1 次移除。記錄 2 次請求的路徑、方法、本文的鍵名與型別，回應的狀態碼。不記值、id 與 header。結束時確認 `inWatchlist` 回到 false，片單和觀察前相同 | ux-flow 第 3.1 節觀察項目 (3)，REQ-UX-095 | lead（決定 74 判斷），sa 2026-12-24 做完：網頁版送 `POST /envelope`（事件，本文帶 `action_info_block`），不是 GraphQL。片單已還原。`event_type` 的值沒有記。交 lead（決定 74）。 |
| 81 | 下次 Disney+ 觀察時順便做：用目前的設定檔（不切換）找 1 部看得到的影集，記錄詳細頁 `getPage` 的 `details` 容器 `credits[]`（`heading` 與順序）與 `standard_art` 容器的 `items[]` 數量。找不到就不補，記「沒有看得到的影集」 | lead 決定 196 第 2 點 | sa（REQ-UX-093、094） |

### YouTube（T1～T6 的同一次，2026-12-25）

2026-12-25 lead 已把 YT-OBS（T1～T6 與第 82～85 項）交給 qa。

lead 開的 Chrome 測試視窗（YouTube 測試設定檔，使用者已登入免費帳號）。和 T1～T6 同一次做，不另外安排。只記 `browseId` 的字首與長度，不記播放清單 id 與帳號資料。結果交 sa（REQ-YT-045）與 lead。

| # | 項目 | 來源 | 結果給誰 |
|---|---|---|---|
| 82 | 打開 1 個自己的播放清單：網頁送的 `POST /youtubei/v1/browse` 的 `browseId` 字首與長度（預期 `VL` 加播放清單 id） | REQ-YT-045（fdb96b56），lead `y-play-tech.md` 第 4 節 | sa，lead |
| 83 | 列出自己的所有播放清單的頁面：網頁送的請求路徑與 `browseId` 字首、長度 | 同上 | sa，lead |
| 84 | 網頁版播放 1 部沒有廣告的一般影片 2 分鐘：記錄 `/api/stats/watchtime` 每次送出的時間（從開始播放算起的秒數）。只記時間，不記參數值 | lead `yt-catalog-708-lead.md` 第 2 節 (2)（Y-PLAY 的 `WATCHTIME_FIRST_S=10`、`INTERVAL_S=30` 是暫定值） | lead，Y-PLAY-WIRE |
| 85 | 和第 84 項同一次：網頁版送 `/api/stats/watchtime` 時有沒有帶 cookie。只記有或沒有，不記 cookie 的名稱與值 | lead `wt/lead-build/r713.md` B 第 4 點（Y-PLAY-WIRE 的統計請求現在只帶 User-Agent） | lead，Y-PLAY-WIRE（結果出來後照網頁版改） |
| 86 | 下一次 omniplay 的 YouTube 實測時順便量（不是網頁版）：WebKitGTK 輔助程序執行中的 PSS 1 次（MiB，從指令輸出複製）。只量數字，不記網址與 token | REQ-YT-026（0ed55bcb） | sa，lead |

- 第 82～85 項與 T1～T6 已做（`docs/qa/YT-OBS.md`，0639ecdb，2026-12-25）。82、83：sa 依結果定案 REQ-YT-045（7ce6a01b），Y-CATALOG 的程式已是 `FEplaylist_aggregation` 與 `VL`，不用另開修正。84、85：交 lead 判斷 Y-PLAY-WIRE 的統計要不要改（網頁版第 1 次 2～9 秒，之後間隔 10、10、13、40、40 秒，全部帶 cookie）。T2、T4、T6：交 lead 寫 Y-ADS-PLAY 的技術段落。
- 第 86 項已做（`docs/qa/YT-FIRST.md` 最後一段，2026-12-25）：輔助程序合計 PSS 554.2、625.1 MiB（2 次，含 WebKit 子程序），播放器 254.4、256.8 MiB。sa 已記進 REQ-YT-026（387bf45d），輔助程序的上限 800 MiB（54e7caee），2 次都在上限內。

### 每次 Netflix 播放都看的項目

- omniplay 播完回首頁時，log 有 `page update ... result=error` 就記 `kind=` 的值，通知 lead（DEF-HOME-UPDATEPAGE，lead `wt/lead-build/updatepage-kind-lead.md`）。

### 不用等觀察的任務

- UX-REMIND：前提已滿足。REQ-UX-082（53ae7829）已寫，DEF-EP-UNRELEASED 已合併（58b397c1，v0.16.0）。可以用空出的本機名額派。 2026-12-24 已派（#549，design-256，決定 175）。`AddReminder`、`RemoveReminder` 的 persisted query id 由 qa 在第 1 批記錄（lead 已交 qa）。

## 選做（只開搜尋，不播放）

| # | 項目 | 來源 | 結果給誰 |
|---|---|---|---|
| 7 | 搜尋「love」時網頁版不顯示的 `81365135`：記錄它在回應中的種類（`__typename` 或 `summary.type`）與可播放相關的欄位名稱，只記名稱與布林值，不記片名。點開它的詳細頁，記錄網頁版的反應 | lead 決定 114 | lead。確定是刻意過濾，而且 omniplay 能用同一個欄位判斷時，pm 登錄缺陷 |

## 要播放（rc 的 Netflix 段）

| # | 項目 | 來源 |
|---|---|---|
| 6 | DEF-NEXT-START-POS 驗收 4：自動換集後從 `seamlessStart` 開始 | `docs/triage/DEF-NEXT-START-POS.md` 6.3 節 |
| 10 | O-PP2：網頁版 `postplay` 的 Falcor call 送出的 3 個 `param` 的值。DEF-NEXT-START-POS Redo 要用，越早越好 | `docs/triage/DEF-NEXT-START-POS.md` 8.3 節 |
| 11 | 開始播放時的載入畫面：是不是全畫面、底色、轉圈圖示的大小、位置與顏色、有沒有片名、返回鍵與文字、到播放畫面出現的時間。換下一集時有沒有同樣的畫面。只記數值，不截圖。細項 11a～11i 照 `handoff/UX-LOADING-sa.md`。2026-12-18 沒做：權限檢查擋下 qa 在網頁版播正片，等使用者決定（允許 qa、使用者自己看、先不做） | `handoff/USER-UX-LOADING.md`、REQ-UX-070（UX-LOADING） |
| 14 | 換下一集時的音軌與字幕：在第 1 集把音軌換成不是預設的語言、開 1 種字幕，讓它自動換到下一集。記錄下一集開始時選到的音軌語言、字幕語言與開關。只記語言代碼。細項 14a～14e 照 `handoff/NEXT-AUDIO-sa.md` | `handoff/USER-NEXT-AUDIO.md`、REQ-PLAY-063（PLAY-NEXT-AUDIO 的字幕部分） |
| 15 | 片頭的位置：播 1 部有片頭的影集，網頁版有沒有「跳過片頭」按鈕，出現與消失的時間。manifest 或其他回應中片頭區段的欄位名稱與型別（`docs/ux-flow/research.md` 第 7 節第 1、2 項：manifest 有沒有片頭位置、「略過介紹」對應什麼區段）。Disney+ 同樣的項目用 Disney+ 帳號另外做。只記欄位名稱、型別與時間 | `docs/ux-flow/research.md` 第 1、7 節（UX-SKIP-NF） 2026-12-24 OBS-BATCH-1 部分完成（按鈕時間有；manifest 經 MSL 加密，片頭欄位讀不到）（`docs/qa/NF-OBS-BATCH1.md`，963498d4）。 網頁觀察結案（lead `wt/lead-build/obs-batch1-lead.md`，2026-12-24）：改從 omniplay 的 manifest 讀，見 TD-NF-MANIFEST-LOG。 |
| 16 | 我的清單的寫入：網頁版加入與移出我的清單時，`AddToPlaylist`、`RemoveFromPlaylist` 的 persistedQuery `id` 與版本、`entityId` 的格式、`trackId` 和哪個回應的欄位相同。會改帳號資料：只用原本不在清單的片，做完移除。不用播放 | `docs/ux-flow/research.md` 第 7 節第 8 項（UX-MYLIST-NF） 2026-12-23 NF-OBS-12E16 做完（`docs/qa/NF-OBS-12E16.md`，決定 157）。 |
| 29 | Netflix 開始播放時的預設音軌：(a) manifest 的音軌相關欄位（例如 `defaultTrackOrderList`、`isNative`），每條軌的語言代碼與順序，只記欄位名稱與語言代碼。(b) 網頁版第 1 次播 1 部片時選到的音軌，和設定檔語言設定的關係。(c) 把 1 部片換成不是預設的音軌，離開後從詳細頁重播：同一部片與另一部片的預設音軌各是什麼（服務端有沒有記住每部片或設定檔的選擇）。每部播 10 秒以內，每播完 1 部確認 license 已釋放 | `handoff/USER-AUDIO-DEFAULT.md`（NF-AUDIO-PREF），結果給 sa、lead |
| 45 | 網頁版換音軌後的下一個 `event/1`：`audioTrackId` 是不是新音軌的 `new_track_id`。只記鍵名與「是或否」，不記值。網頁版播放，每部 10 秒以內，播完確認 license 已釋放，結束前把音軌換回原本的預設 | `wt/lead-build/audio-pref-obs-pm.md`（lead，issue #389，2026-12-19） (a) | lead，sa（NF-AUDIO-PREF 的後續；NF-AUDIO-PREF 不等這項） |
| 46 | 網頁版換音軌的當下：有沒有送 `event/1` 以外的請求（例如設定檔偏好的請求）。有的話，記端點與鍵名。和第 45 項同一次播放 | `wt/lead-build/audio-pref-obs-pm.md`（lead，issue #389，2026-12-19） (b) | lead，sa（NF-AUDIO-PREF 的後續；NF-AUDIO-PREF 不等這項） |
| 47 | 正片的 manifest：有沒有 `recommendedMedia.audioTrackId`。有的話，是不是等於音軌清單的第 1 條（只記「是或否」）。和第 45 項同一次播放 | `wt/lead-build/audio-pref-obs-pm.md`（lead，issue #389，2026-12-19） (c) | lead，sa（NF-AUDIO-PREF 的後續；NF-AUDIO-PREF 不等這項） 2026-12-24 OBS-BATCH-1 沒有做完（manifest 經 MSL 加密）（`docs/qa/NF-OBS-BATCH1.md`，963498d4）。 網頁觀察結案（lead `wt/lead-build/obs-batch1-lead.md`，2026-12-24）：改從 omniplay 的 manifest 讀，見 TD-NF-MANIFEST-LOG。 |
| 30 | Disney+ 同第 29 項的 (b)、(c)。併入 DSN-OBS-AUD，用第 21 項那次的 Disney+ 租約，不用 Netflix 租約。每部播 10 秒以內，每播完 1 部確認 license 已釋放 | `handoff/USER-AUDIO-DEFAULT.md`（DSN-OBS-AUD、DSN-AUDIO-PREF），結果給 sa、lead 2026-12-24 OBS-BATCH-2 做完（設定檔的 `playbackLanguage` 改過後已還原）（`docs/qa/NF-OBS-BATCH2.md`，9df48511）。 |
| 69 | Q-VTT-TSMAP：Netflix `webvtt-lssdh-ios8` 字幕的 `X-TIMESTAMP-MAP`。用 omniplay（不是網頁版）播 1 部有這種字幕的片 30 秒以內，開字幕，記錄字幕檔的 `X-TIMESTAMP-MAP` 值與字幕出現時間和畫面對話的差（秒）。選已看完或沒看過的集（主要播放會改書籤），記錄播放前後的書籤。播完確認 license 已釋放 | lead 決定 170（2c92ae7a，`wt/lead-build/slots-170-pm.md`，2026-12-24），Q-VTT-TSMAP（REQ-PLAY-053） | pm 判定 Q-VTT-TSMAP；需要偏移時 lead 開修正任務。排在 DEF-EP-UNRELEASED 的 rc 驗收之後的下一次 Netflix 租約 2026-12-24 TD-VTT-TSMAP-LOG 已合併（1fb6224a），可以做：用 main 的 omniplay，log 有 `[subs] tsmap` 與前 3 句的 `[subs] cue`。 2026-12-24 第 3 批做完：`tsmap none`，Q-VTT-TSMAP Done（`docs/qa/NF-OBS-BATCH3.md`，4dcffb71）。 |

## 預告片（R-UXTRAILER，2026-12-18）

- 來源：`wt/lead-build/trailer-obs-pm.md`。細節在 `docs/ux-flow/research-trailer.md` 第 7 節（PR #349）。
- 網頁版的自動預告會取得 license。第 18～20 項要用 Netflix 租約，和要播放的項目排在同一次租約內做。做完確認 license 已釋放。
- 用 nf-web Chrome（CDP 9336，無頭）。只記欄位名稱、數量、種類與 id。不記 URL 的查詢參數、token 與 license 內容。
- 第 22～26 項是 UX-TRAILER-BTN（REQ-UX-072）的觀察，可以和第 19、20 項一起做。第 24～26 項要播預告，用同一次 Netflix 租約。
- 第 18～20、22～26 項已做（`docs/qa/NF-OBS-TRAILER.md`，3ef79cd5）。要補做的項目列在報告最後一節。第 31 項是 lead 決定 119 加的，還沒做。
- 第 31、35～41 項已做（`docs/qa/NF-OBS-1219.md`，DEF-SEEK-SHRINK 的同一次租約，2026-12-19）。結果交 sa、lead。第 29 項沒有做，留到下一次租約。
- 第 29、42～44 項已做（`docs/qa/NF-OBS-1219.md` 第 2 次租約，2026-12-19）。DEF-NF-PINOT-ORDER 取消（2 邊相同）。第 29 項結果交 sa（NF-AUDIO-PREF）。
- 第 45、46 項已做（`docs/qa/NF-OBS-1219.md` 第 3 次租約，NF-AUDIO-PREF 的同一次租約，2026-12-19）。結果交 lead。第 47 項（`recommendedMedia.audioTrackId`）未觀察（lead，2026-12-19），留在清單。lead 決定 128：omniplay 換音軌只對這次播放有效（已知的限制），不為了這件事送遙測請求。
- 第 48～52 項已做（`docs/qa/NF-OBS-1220.md`，ca726aff，2026-12-20）。結果交 sa、lead。第 50 項（類似影片卡片，`role=button` 沒有 `href`）與第 52 項的主打區「播放」「更多資訊」（沒有 `href` 的按鈕）沒有實點，判讀 [不確定]。
- 第 53 項已做（`docs/qa/DEF-BILLBOARD-UNAVAILABLE.md`，3d93473d，2026-12-20）。結果交 sa、lead。
- 第 60 項已做（`docs/qa/NF-OBS-DM138.md`，af3640eb，2026-12-21）。結果交 lead（DEF-TRAILER-NOID）。
- 第 62 項已做（`docs/qa/NF-OBS-TG139.md`，45d79a5b，2026-12-21）。結果交 lead、design-213（UX-DETAIL-COLLECTION 第 2 段）。
- 第 64 項已做（`docs/qa/NF-OBS-SN143.md`，2026-12-22）：季選單文字是「第 1 季」，回應中沒有值等於它的鍵。季的 node 有 `title`（string）。UX-DETAIL-WEBTEXT-NF 的做法由 lead 決定。
- 第 55～58 項、第 28 項 O1～O4 已做（`docs/qa/NF-OBS-DSN-1221.md`，5eff2fe5，2026-12-21）。結果交 sa（REQ-UX-072 的 Disney+ 部分、DSN-PROGRESS-READ 的 REQ）、lead。
- 第 55～58 項是 UX-TRAILER-DSN 的 Disney+ 觀察（lead 決定 137）：Disney+ 網頁版測試瀏覽器（headless），lead 發 Disney+ 租約。排在 0.7.0 的詳細頁任務之後，不急。
- research-trailer 的 T-5（名額已滿時開詳細視窗）不做（lead 決定）。它要同時播 2 部，違反單一租約的規則。

| # | 項目 | 研究文件 | 結果給誰 |
|---|---|---|---|
| 18 | 滑鼠停在一般排的 1 張卡片，等預告播 10 秒，再移開。記錄：預告 id 的欄位名稱、`licensedmanifest` 的次數、license 請求的次數與時間點、移開後 10 秒內有沒有 release 請求、`<video>` 的解析度、編碼與有沒有加密 | T-1 | swe 或 sa（research-trailer 的 [待觀察]），lead |
| 19 | 開 1 部電影的詳細視窗，預告播 10 秒後關閉。記錄第 18 項的內容。另記錄 `promoVideoId` 和播放的 `<video>` 來源是否對應，license 請求是預告的還是正片的 | T-2 | 同上 |
| 20 | 在詳細視窗的「預告片和更多」區塊點 1 個預告。記錄網址的 id、`<video>` 有沒有加密、播放時有沒有 license 請求 | T-3 | 同上 |
| 21 | Disney+：停在 1 張卡片 10 秒，再開 1 部片的詳細頁 10 秒。記錄網頁版是否自動播預告、`getPage` 回應的 `actions[].type` 清單、`mediaPayload` 的次數、播放清單 `#EXT-X-KEY` 的 `METHOD`、license 請求的次數。用 Disney+ 帳號，不用 Netflix 租約 | T-4 | 同上 2026-12-24 OBS-BATCH-2 做完：卡片停留與詳細頁都沒有自動預告（`docs/qa/NF-OBS-BATCH2.md`，9df48511）。 |
| 22 | 預告按鈕的位置：詳細視窗中手動播預告的入口在哪裡（上方按鈕列，或「預告片和更多」區塊）。是第幾個區塊，在集數清單的上面或下面。不用播放 | `handoff/UX-TRAILER-BTN-obs-sa.md` A | sa（REQ-UX-072） |
| 23 | 預告按鈕的樣式：入口的寬高、圓角、底色、文字或圖示、字級與顏色，滑鼠停留時的變化。區塊中每個預告的縮圖大小與標題的字級。不用播放 | `handoff/UX-TRAILER-BTN-obs-sa.md` B | sa（REQ-UX-072） |
| 24 | 預告結束：預告播完時與按返回時，各回到哪個畫面（詳細視窗、首頁或其他） | `handoff/UX-TRAILER-BTN-obs-sa.md` C | sa（REQ-UX-072） |
| 25 | 觀看進度：播預告 30 秒再返回。記錄「繼續觀看」排有沒有出現這部片或改變位置，這部片的詳細視窗播放鍵文字有沒有變成「繼續播放」 | `handoff/UX-TRAILER-BTN-obs-sa.md` D | sa（REQ-UX-072） |
| 26 | 預告的播放畫面：有沒有下一集按鈕、選集清單、跳過按鈕 | `handoff/UX-TRAILER-BTN-obs-sa.md` E | sa（REQ-UX-072） |
| 31 | 預告的 manifest 請求（lead 決定 119 第 3 點）：網頁版播預告時送的、沒有 `licensed` 的 `/playapi/cadmium/manifest/1`，記錄請求本文的鍵名（是不是 MSL 包裝），與 `viewableIds` 和詳細視窗資料的 `promoVideo.id` 是否相同。只記鍵名與「相同或不同」，不記值與 id。只用網頁版本身會送的請求。和 `docs/qa/NF-OBS-TRAILER.md`「下次要補的項目」的第 19 項一起做 | lead 決定 119 | lead，sa（REQ-UX-072）。UX-TRAILER-BTN 的派工前提 |
| 55 | Disney+ 網頁版：開 1 部影集與 1 部電影的詳細頁。預告在頁面的哪裡（分頁名稱、位置），點了是在頁面中播放還是全螢幕 | lead 決定 137（e0cecbe0），`wt/lead-build/trailer-dsn-137-pm.md`，2026-12-21 | sa（REQ-UX-072 的 Disney+ 部分），pm（UX-TRAILER-DSN 的前提） |
| 56 | Disney+：預告 id 從哪個請求的哪個欄位來（只記請求名稱、欄位路徑與型別，不記登入資料）。omniplay 現有的 Disney+ 詳細頁請求有沒有這個欄位 | lead 決定 137（e0cecbe0），`wt/lead-build/trailer-dsn-137-pm.md`，2026-12-21 | sa（REQ-UX-072 的 Disney+ 部分），pm（UX-TRAILER-DSN 的前提），lead |
| 57 | Disney+：播預告時的請求。playback 的 scenario 是否和正片相同、有沒有加密、取了幾次 license、結束後有沒有釋放 | lead 決定 137（e0cecbe0），`wt/lead-build/trailer-dsn-137-pm.md`，2026-12-21 | sa（REQ-UX-072 的 Disney+ 部分），pm（UX-TRAILER-DSN 的前提），lead |
| 58 | Disney+：沒有預告的片，詳細頁怎麼顯示 | lead 決定 137（e0cecbe0），`wt/lead-build/trailer-dsn-137-pm.md`，2026-12-21 | sa（REQ-UX-072 的 Disney+ 部分），pm（UX-TRAILER-DSN 的前提） |

## 規則

- 網頁版觀察中，點選集或類似內容的卡片時，只點卡片的資訊區或展開鍵，不點海報（lead，2026-12-19：NF-OBS-1219 第 40 項點海報時網頁版直接播放約 3 秒）。
- 選集（`titleGroup--container`）的卡片連資訊區也會直接播放：不點選集卡片的任何位置，只讀 DOM。類似影片的卡片只點展開鍵，點擊前先在 DOM 確認元素是展開鍵。每次點擊後 `location.pathname` 一變成 `/watch`，立刻轉到 about:blank 再回報（lead，`wt/lead-build/rc070-web-incident-lead.md`，2026-12-22）。
- 第 65 項部分結論（2026-12-22）：網頁版點選集卡片直接播放，不開第 2 層，選集部分沒有網頁版可以參考。剩類似影片卡片，下次只點展開鍵確認。在那之前，第 2 層照現在的做法，不登錄缺陷（lead）。
- TD-NF-HOME-PINOT（PR #351）的 qa 帳號實測和第 18～27 項用同一次 Netflix 租約。
- 網頁播放前先記錄書籤。只選沒有進度的集，不選已看完的集（網頁版會從頭播，書籤會被改掉）。網頁播放停止後，下一次播放（omniplay 或網頁）確認沒有 E123，出現時通知 lead（lead `wt/lead-build/obs-batch1-lead.md`，2026-12-24 第 2 點）。
- 只記版面、欄位名稱與數值。不截服務內容的畫面，不記帳號資料。
- 觀察腳本在寫入檔案或印出前，就過濾 license 內容的值（例如 manifest 本文的 `common.challenge`、license 請求與回應的本文）。只記鍵名（lead 決定 127 第 3 點，2026-12-19）。
- 第 1～5、7～9、11～77 項的結果出來前，這些項目對應的程式不改。
