# qa 觀察紀錄：NF-OBS-NEXT 第 48～52 項（2026-12-20）

- **租約：** NF-OBS-1220（lead 發，到 22:14）。21:27 歸還。
- **網頁版：** lead 開的測試瀏覽器（CDP `127.0.0.1:9336`，無頭，靜音）。用 `Page.navigate` 開首頁。出現設定檔選擇畫面時點 #2 1 次。每個腳本結束時回到 `about:blank`。
- **做法：** 滑鼠用 `Input.dispatchMouseEvent` 移動與捲動。`Runtime.evaluate` 只讀 `elementFromPoint`、屬性與 `getComputedStyle`。第 51 項另用 CDP `Animation` 事件（只讀）。不在頁面插入程式。
- **點選：** 展開鍵 3 次（開詳細視窗）。第 52 項第 3 步的實點 3 次，每次 5 秒後離開（`about:blank`）。主打區的鍵與「類似影片」的卡片沒有點。
- **記錄規則：** 不記片名、id、cookie、token、URL 參數值。`href` 的 id 寫成 `<id>`，參數只記名稱。不截圖。
- **版面：** 這次首頁的排是 `data-uia=carousel-row-section-N`，卡片是 `a[data-uia=standard-card]`，「繼續觀看」排是 `a[data-uia=progress-card]`。展開的卡片是 `[data-uia=modal-motion-container-MINI_MODAL]`，詳細視窗是 `modal-motion-container-DETAIL_MODAL`。舊的 `.lolomoRow` 0 個。

## 第 52 項：點卡片各位置的結果

判讀照交接單：`/watch/` 是「直接播放」，`?jbv=` 或展開鍵是「開詳細視窗」，其他是「不確定」。「不確定」的位置實點 1 次。

| 位置 | 判讀 | 依據 |
|---|---|---|
| 主打區「播放」 | 不確定（沒有點） | `button[data-uia=play-video-button]`，`aria-label`「播放」，沒有 `a` 與 `href`，游標 `pointer`。lead 指示只讀屬性 |
| 主打區「更多資訊」 | 不確定（沒有點） | `button[data-uia=billboard-more-info]`，`aria-label`「精選內容：<片名>, 第 N 季」，沒有 `href` |
| (a) 一般排的卡片，還沒展開 | 開詳細視窗 | `a[data-uia=standard-card]`，`href` `/browse?jbv=<id>`，`aria-label` 是片名，游標 `pointer` |
| (b) 展開後：圖片／預告區 | 直接播放 | `div[data-uia=previewModal--player_container]`，在 `role=dialog` 內，沒有 `a`。實點：1 秒後網址是 `/watch/<id>`，2 秒後影片在播 |
| (b) 展開後：播放鍵 | 直接播放 | `a[data-uia=play-button]`，`role=link`，`href` `/watch/<id>?trackId&tctx`，`aria-label`「下一集」（影集） |
| (b) 展開後：資訊區（片名、標籤列） | 開詳細視窗 | 整區在 `a` 內，`href` `/title/<id>?dpRightClick&trackId&trackIdJaw&trackIdEpisode&trackIdTitleGroup&trackIdSimilars&trackIdTrailer`。沒有實點。NF-OBS-1219 開 `/title/<id>` 時是詳細視窗 |
| (b) 展開後：展開鍵 | 開詳細視窗 | `button[data-uia=expand-to-detail-button]`，`aria-label`「expand to detail modal」。點了 3 次，都開 `DETAIL_MODAL` |
| (c) 「繼續觀看」的卡片，還沒展開 | 開詳細視窗 | `a[data-uia=progress-card]`，`href` `/browse?jbv=<id>` |
| (c) 展開後：圖片／預告區 | 直接播放（推定） | 元素和 (b) 相同（`previewModal--player_container`，沒有 `a`）。沒有另外實點 |
| (c) 展開後：播放鍵 | 直接播放 | `a[data-uia=play-button]`，`href` `/watch/<id>?trackId&tctx`，`aria-label`「接續播放」 |
| (c) 展開後：資訊區 | 開詳細視窗 | 同 (b)，`href` `/title/<id>?...` |
| (c) 展開後：展開鍵 | 開詳細視窗 | 同 (b) |
| (d) 詳細視窗：上方圖片區 | 直接播放 | `div[data-uia=previewModal--player_container]`，沒有 `a`。實點（「繼續觀看」的片）：1 秒後 `/watch/<id>`，2 秒後影片在播 |
| (d) 詳細視窗：播放鍵 | 直接播放 | `a[data-uia=play-button]`，`href` `/watch/<id>?trackId&tctx`，`aria-label`「接續播放」 |
| (d) 詳細視窗：集的列 | 直接播放 | `div[data-uia=titleCard--container]`，`role=button`，有 `aria-label`，`tabindex=0`，沒有 `href`。實點目前這集的資訊區：1 秒後 `/watch/<id>`，3.5 秒後影片在播，有 `pbo_licenses` 請求 |

- 展開的卡片中，展開鍵與資訊區以外的位置（圖片區、播放鍵）都直接播放。「加入清單」「評分」「設定提醒」是按鈕，這次沒有判讀。
- 還沒展開的卡片是 `?jbv=`。滑鼠停住約 0.35～0.75 秒後，卡片已換成展開的卡片，所以使用者點到的通常是展開的卡片。
- 實點 3 次的請求：`PlaybackStartData`、`PlayerMetadataData`、`PlayerMetadataTrackIds`、`CLCSInterstitialPlaybackAndPostPlayback`（都是 `POST www.netflix.com/graphql`）。集的列另有 `POST /nq/msl_v1/cadmium/pbo_licenses/...`。
- 「繼續觀看」的片實點 2 次，各播約 3 秒。觀看進度可能前進幾秒。

## 第 48 項：詳細視窗集清單的列樣式

用「繼續觀看」的影集開詳細視窗（10 列，第 4 列是目前這集，有 `current` class）。

| 項目 | 一般的列 | 目前這集的列 |
|---|---|---|
| 底色 | 透明 `rgba(0, 0, 0, 0)` | `rgb(51, 51, 51)` |
| 外框 | 下框 1px `rgb(64, 64, 64)`。第 1 列另有上框 1px `rgb(64, 64, 64)` | 同左 |
| 圓角 | 4px | 4px |
| 文字 | 集名 `rgb(255, 255, 255)`，集數與簡介 `rgb(210, 210, 210)` | 同左 |

- 滑鼠停在列的資訊區（`:hover` 是 true）：列的底色、外框、文字顏色都不變。唯一的變化是縮圖中央的播放圖示，`opacity` 0 → 1。圖示是圓形，底色 `rgba(30, 30, 20, 0.5)`，外框 1px 白色。一般的列與目前這集的列相同。
- `outline` 是 `3px none` 白色，沒有顯示。用鍵盤移動焦點時的樣式 **[不確定]**，這次沒有觀察。

## 第 49 項：`VideoDetailsModalSimilars`

- 請求：`POST www.netflix.com/graphql`，狀態 200。點展開鍵開詳細視窗時送 1 次（2 部片都有）。
- 本文的鍵：`operationName`、`variables`、`extensions`。
- `extensions.persistedQuery`：`id` 是 `a10fe1f8-67dd-433d-b9c5-71bcc06df2a1`，`version` 是 `102`。
- `variables` 的鍵：`enableEntityCapabilityStates`、`provideCanonicalEntityView`、`artworkContext`、`ids`、`isKids`、`opaqueImageFormat`。
- 同一次開詳細視窗的 GraphQL 順序：`PreviewModalEpisodeSelector`、`VideoDetailsModalSimilars`、`PreviewModalEpisodeSelectorSeasonEpisodes`。

## 第 50 項：「類似影片」卡片的圖片

- 卡片：`div[data-uia=titleCard--container]`，`role=button`，有 `aria-label`，`tabindex=0`。沒有 `a`、`href`、`title`。游標 `pointer`。
- 滑鼠停在圖片上：圖片中央的播放圖示 `opacity` 0 → 1（`.titleCard-playIcon` 的 `svg`，`role=img`，沒有 `aria-label`）。沒有 `role=tooltip` 的提示。卡片底色不變。
- 判讀 **[不確定]**：屬性中沒有「開詳細頁」或「播放」的資訊。卡片和集的列用同一種元素（`titleCard--container`、`titleCard-playIcon`），集的列點了直接播放（第 52 項 (d)）。照規則沒有點。

## 第 51 項：首頁卡片展開的曲線

- 2 張卡片（不同的排）。滑鼠在第 20 ms 移到海報中央。卡片寬 270 px，展開後 405 px（1.5 倍）。
- 取樣用頁面的 `requestAnimationFrame`。主執行緒忙，取樣間隔是 9～60 ms，不是每 10 ms。
- 展開用 `transform: scale`，從 0.667 到 1。下表的寬是 `getBoundingClientRect` 的寬。

| 卡片 1：ms | 寬 | 不透明度 | | 卡片 2：ms | 寬 | 不透明度 |
|---|---|---|---|---|---|---|
| 746.4 | 270.0 | 0 | | 753.9 | 270.0 | 0 |
| 787.2 | 274.1 | 0 | | 782.0 | 274.1 | 0 |
| 809.9 | 323.1 | 0.333 | | 799.5 | 314.2 | 0.333 |
| 847.7 | 356.0 | 0.665 | | 818.9 | 350.8 | 0.667 |
| 880.4 | 366.9 | 1 | | 829.9 | 362.9 | 1 |
| 906.5 | 389.7 | 1 | | 868.3 | 385.8 | 1 |
| 944.0 | 397.1 | 1 | | 918.6 | 397.7 | 1 |
| 1007.6 | 401.7 | 1 | | 1010.6 | 402.0 | 1 |
| 1076.9 | 405.0 | 1 | | 1074.7 | 405.0 | 1 |

- 開始展開：滑鼠停住後約 730 ms（以寬還沒變的最後 1 格為開始：746.4、753.9 ms）。
- 寬到 1.3 倍（351 px）：開始後約 65～101 ms。
- 不透明度到 1：開始後約 76～134 ms。
- 真正停下：開始後約 321～331 ms（寬 405.0，`scale` 1）。
- CDP `Animation` 事件：展開時同時開始 5 個 Web Animation，都是 300 ms。3 個 `linear`，2 個 `cubic-bezier(0.25, 0.1, 0.35, 1)`。另有 `opacity` 的 CSS transition 250 ms `cubic-bezier(0.17, 0.67, 0.83, 0.67)`，與 50 ms、117 ms 的 `linear` 各 1 個。各動畫對應哪個元素與屬性 **[不確定]**（事件沒有給關鍵影格的屬性）。

## 原始資料

- qa scratchpad 的 `nfa/web_o52*.mjs`、`nfa/web_o51.mjs` 與輸出的 JSON（本機，沒有 commit）。輸出寫檔前已遮蔽片名與 id，`selfScan` 0 筆。
