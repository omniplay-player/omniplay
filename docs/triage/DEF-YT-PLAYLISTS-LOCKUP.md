# DEF-YT-PLAYLISTS-LOCKUP：YouTube「播放清單」頁是 0 個

triage，2026-12-26。來源：qa `docs/qa/Y-PLAYLISTS-OBS.md`，qa 的 omniplay log（main 503ba7d0，`apr1.log`）。這次只讀程式與 log，沒有送 YouTube 的請求。

## 結論

- 根因：`src/youtube_catalog.rs` 的 `playlists_of` 只找 `gridPlaylistRenderer` 與 `playlistRenderer`。網頁版 `FEplaylist_aggregation` 的回應現在用 `richGridRenderer.contents[].richItemRenderer.content.lockupViewModel`，共 19 個，沒有這 2 種 renderer。
- 找不到時，`playlists_of` 回傳空的清單，不是錯誤。所以 log 是 `youtube reply page=playlists playlists=0`，畫面是「這裡沒有影片」，看不出格式變了。
- 首頁、訂閱的卡片已經讀 `lockupViewModel`（`card_of_lockup`），播放清單頁沒有跟著改。

## 證據

- qa 的網頁版記錄：
  - `browse_id` 是 `FEplaylist_aggregation`，和 `BROWSE_PLAYLISTS` 相同。
  - 有 19 個 `lockupViewModel`：`contentType` 是 `LOCKUP_CONTENT_TYPE_PLAYLIST` 18 個、`LOCKUP_CONTENT_TYPE_COURSE` 1 個。
  - id 的字首是 `WL` 1、`LL` 1、`PL` 12、`RD` 3、其他 2。
- omniplay 的 log：
  - `/youtubei/v1/browse status=200`，接著是 `reply page=playlists playlists=0`。
  - 中間沒有錯誤，也沒有 `reply renderers=[…]` 行。
- `playlists_of` 的程式：
  - `collect(&root, &["gridPlaylistRenderer", "playlistRenderer"], …)` 的結果是空的時，`map` 與 `collect` 回傳 `Ok(vec![])`。
  - `playlists_of` 不呼叫 `log_shape`，所以 log 沒有這個回應的 renderer 名稱。
- omniplay 的回應是不是也是 `lockupViewModel`：log 沒有記，不能直接確認。狀態碼是 200，而且 2 種舊 renderer 都是 0 個，和網頁版的結構一致 [推論]。修正加了 log 之後，第 1 次執行就能確認。
- 測試：`youtube_catalog.rs` 的假回應只有 `gridPlaylistRenderer`（`PLtest`、`mine`、1234），所以沒有發現。

## 影片數會讓整頁失敗

- `playlists_of` 的影片數是必要欄位。找不到 `videoCountText`、`videoCountShortText`、`videoCount` 時回傳 `protocol("videoCount")`，整頁失敗。
- 改讀 `lockupViewModel` 後，`RD`（合輯）的縮圖上可能沒有影片數 [推論]。照現在的寫法，1 個合輯就會讓整頁變成錯誤。

## 修正交接單（交 lead，技術段落由 lead 定）

主要檔案：`src/youtube_catalog.rs`。範圍只有 `playlists_of` 與它的測試，加 1 行 log。

1. `playlists_of` 加讀 `lockupViewModel`。舊的 2 種 renderer 保留。
   - 只取 `contentType` 是 `LOCKUP_CONTENT_TYPE_PLAYLIST` 的項目。`LOCKUP_CONTENT_TYPE_COURSE` 與其他種類先略過，記到 log 的 `skipped kinds=[…]`，和 `cards_of` 的寫法相同。要不要列出課程，由 lead 決定。
   - 欄位的路徑（qa `docs/qa/Y-PLAYLISTS-OBS2.md` 已確認，標題除外）：
     - id：`contentId`。19 個都有，和 `rendererContext.commandContext.onTap.innertubeCommand.watchEndpoint.playlistId` 的值相同。
     - 標題：`metadata.lockupMetadataViewModel.title.content`，和 `card_of_lockup` 相同。qa 沒有記這個路徑 [推論]。讀不到時照第 2 點略過並記 log，第 1 次執行就看得出來。
     - 影片數：`contentImage.collectionThumbnailViewModel.primaryThumbnail.thumbnailViewModel.overlays[].thumbnailOverlayBadgeViewModel.thumbnailBadges[].thumbnailBadgeViewModel.text`，取文字裡的數字。
   - 影片數文字的格式：qa 的瀏覽器是英文介面，文字是「數字＋`videos`」或「數字＋`video`」。omniplay 送 `hl` = `zh-TW`，文字的單位會不同 [推論]。只取數字，不比對單位。數字可能有千分位逗號，現有的「只留數字」寫法已經處理。
   - 合輯不用解析文字判斷：`RD` 的徽章 `icon` 是 `MIX`，文字沒有數字。課程的 `icon` 是 `GRADUATION_CAP`。
2. 影片數改成可以沒有。
   - `PlaylistInfo.count` 改成 `Option<u64>`，或找不到時用 0 並在畫面不顯示數字。由 lead 選。
   - 缺 id 或標題的項目略過，記 `playlists dropped n=<個數>`。全部都讀不到時，才回傳格式錯誤，和 `cards_of` 的規則（REQ-YT-065）相同。
3. 各種 id 的處理（lead 決定）：
   - `WL`、`LL`、`PL`、`FL`：`contentType` 是 `LOCKUP_CONTENT_TYPE_PLAYLIST`，有影片數，照一般清單列出。
   - `RD`（合輯，3 個）：沒有影片數。用 `VL` 加 `RD` 的 id 送 `browse` 能不能讀出影片 [待觀察]，qa 這次沒有做這 1 項。建議先略過，記到 log 的 `skipped`。
   - `YS`（1 個）：`contentId` 只有 2 個字元，點選是 `reelWatchEndpoint`，也就是 Shorts 的播放。omniplay 不顯示 Shorts（REQ-YT-041），建議略過，記到 log 的 `skipped`。
   - 課程（`PL` 字首，`LOCKUP_CONTENT_TYPE_COURSE`，1 個）：照第 1 點，先略過。
   - 判斷順序：先看 `contentType`，再看 `reelWatchEndpoint` 與 `MIX` 圖示。不用 id 的字首判斷，字首是觀察用的分類。
4. log：
   - `playlists_of` 呼叫 `log_shape`，印 `reply renderers=[…]`。
   - 找到 0 個清單，而且回應有 `richItemRenderer` 時，回傳 `protocol("renderer")`，不回傳空的清單。這和 `cards_of` 的 `unread_items` 規則相同。這樣格式再變時，畫面顯示格式錯誤，不顯示「這裡沒有影片」。
5. 測試（`cargo test`，只用假回應）：
   - 假回應照 qa 記錄的結構，有 5 個 `lockupViewModel`：`WL`（沒有 `itemPlayback`）、`PL`（影片數文字是單數 `video`）、`RD`（`icon` 是 `MIX`，沒有數字）、`YS`（`reelWatchEndpoint`）、1 個 `LOCKUP_CONTENT_TYPE_COURSE`。
   - `WL` 與 `PL` 讀出 id、標題、影片數。`RD`、`YS` 與課程依第 1、3 點的決定。
   - 不會因為 `RD` 沒有影片數而整頁失敗。
   - 只有 `richItemRenderer` 但沒有認得的 renderer 時，回傳格式錯誤。
   - 原本的 `gridPlaylistRenderer` 測試照常通過。

## 要 qa 補記的項目（第 1～4 點已完成，結果在 `docs/qa/Y-PLAYLISTS-OBS2.md`；第 5 點沒有做）

用 9337 的 `/feed/playlists`，只記鍵名、路徑、型別、個數與 id 的字首。不記清單名稱、完整 id、cookie、token。

1. `lockupViewModel` 的直接子鍵名稱。
2. id 在哪個路徑：`contentId`，或 `rendererContext` 下面的 `watchEndpoint.playlistId`。2 個都有時，記字首是否相同。
3. 影片數的路徑，以及 `WL`、`LL`、`PL`、`RD` 各有沒有影片數。
4. 「其他 2」個 id 的字首，例如 `OLAK`、`FL`。
5. 在網頁版點 1 個 `RD` 清單，記開的是 `/playlist` 還是 `/watch`。

## 另外看到的 2 件事（不在這個 DEF 的範圍）

- 播放清單頁沒有清單時，畫面是「這裡沒有影片」。文字寫的是影片，不是播放清單，例如可以改成「沒有播放清單」。交 pm 判斷要不要開任務。
- 讀 1 個播放清單（`VL` 加 id）用 `cards_page`，卡片 renderer 包含 `playlistVideoRenderer` 與 `lockupViewModel`。網頁版的清單內頁現在用哪一種，這次沒有記錄 [待觀察]。修好清單頁之後，qa 開 1 個清單就能確認。
