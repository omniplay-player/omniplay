# 播放器的形式化規格（FORMAL-PLAYER）

- 規格：`docs/formal/player.tla`。
- 模型設定：`docs/formal/player.cfg`。它用修正後的續載。
- 現在的續載：`docs/formal/player-current.cfg.txt`。預期違反 REQ-FML-040，CI 不跑它。
- 需求：`docs/requirements/formal.md` 的 REQ-FML-001～006、REQ-FML-040～044。
- 決定：lead 決定 225。

## 1. 結論

| 模型設定 | 結果 |
|---|---|
| `player.cfg` | 全部性質通過 |
| `player-current.cfg.txt`（現在的 `src/browse_youtube.rs`，`SentCheck = "previous"`） | 違反 REQ-FML-040。反例在第 6.1 節。修正任務是 DEF-YT-CONT-REPEAT |
| `ReturnCheck` 改成 `FALSE`（現在的 `tools/nflease.py`） | 違反 REQ-FML-044。說明在第 6.2 節。修正任務是 TD-NFLEASE-RETURN-CHECK |

其他部分照程式的狀態機寫，性質都通過。
模型沒有寫視窗切換的中間過程，所以找不到 DEF-WINDOW-FS-SIZE（#909）的問題（第 4 節）。

## 2. 執行

本機用 `tla2tools.jar` v1.7.4。sha256 是 `936a262061c914694dfd669a543be24573c45d5aa0ff20a8b96b23d01e050e88`。jar 檔不提交。

在 repo 的根目錄執行：

```bash
java -cp tla2tools.jar tlc2.TLC -workers 2 -metadir "$(mktemp -d)" -config docs/formal/player.cfg docs/formal/player.tla
```

重現第 6.1 節的反例（TLC 只讀副檔名是 `.cfg` 的檔，所以先複製）：

```bash
d=$(mktemp -d)
cp docs/formal/player-current.cfg.txt "$d/current.cfg"
java -cp tla2tools.jar tlc2.TLC -workers 2 -metadir "$d" -config "$d/current.cfg" docs/formal/player.tla
```

規格有 3 個部分：續載（`feed`）、續播位置（`resume`）、播放（`play`）。
3 個部分沒有共用的狀態，`Init` 選 1 個。這樣狀態數是相加，不是相乘。

## 3. 性質與 REQ 的對照

| REQ | 內容 | 模型設定的項目 | 對應的 REQ |
|---|---|---|---|
| REQ-FML-040 | 沒有 token 時不送 | `NoRequestWithoutToken`、`OneRequest` | REQ-YT-046、062 |
| REQ-FML-040 | 同一個 token 不送 2 次 | `SentOnce` | REQ-YT-046 |
| REQ-FML-040 | 不用標籤的 token | `CardTokenOnly` | REQ-YT-130 |
| REQ-FML-040 (a) | 「沒有更多影片」的時機 | `EndLineWithoutToken` | DEF-YT-HOME-MORE |
| REQ-FML-040 (b) | 不漏頁，不重複 | `PagesInOrder` | DEF-YT-HOME-MORE |
| REQ-FML-041 | 續播位置的來源 | `ResumeFromService` | REQ-YT-093 |
| REQ-FML-042 | YouTube 開在一般視窗或最大化 | `YouTubeOpensInWindow` | REQ-YT-120 |
| REQ-FML-042 | 切換全螢幕 2 次 | `ToggleTwice` | REQ-PLAY-041、REQ-YT-121 |
| REQ-FML-042 | 不改播放畫面記住的狀態 | `YouTubeKeepsMemory` | REQ-YT-122 |
| REQ-FML-042 | 返回與接續時的視窗 | `BrowseWindowBack`、`NextKeepsWindow` | REQ-UX-096、REQ-YT-092 |
| REQ-FML-043 | `Esc` | `EscYouTube`、`EscOther` | REQ-YT-121、REQ-BRW-024 |
| REQ-FML-043 | `Q` | `QKey`、`BackToOrigin` | REQ-UX-101 (d)、REQ-BRW-030 |
| REQ-FML-043 | `Backspace` | `BackspaceKey`、`BackToOrigin` | REQ-YT-121 |
| REQ-FML-044 | 有租約才播放 | `PlayOnlyWithLease`、`OneLicense` | `docs/process/autoflow.md` 第 6 節 |
| REQ-FML-044 | 先釋放 license，再回到畫面 | `ReleaseBeforeBack` | REQ-BRW-024 |
| REQ-FML-044 | 租約最後會歸還 | `LeaseReturned`、`PlayCloses` | `docs/process/autoflow.md` 第 6 節 |

- `TypeOK` 檢查變數的型別，沒有對應的 REQ。
- `INVARIANTS` 的項目檢查 1 個狀態。
- 視窗與按鍵的性質要比較按鍵前後的 2 個狀態，所以寫成 `[][...]_vars`，列在 `PROPERTIES`。它們也是安全性質，不需要公平性假設。
- 只有 `LeaseReturned` 與 `PlayCloses` 是 liveness。
- 正常結束的狀態是 `Finished`。其他狀態沒有下一步時，TLC 回報死結。

3 個性質的解讀：

- `EndLineWithoutToken`：程式主動停止續載時，也顯示「沒有更多影片」。停止的條件是 token 重複，或連續 3 頁沒有卡片（`wt/lead-build/pm-yt-home-more-fix.md`）。這時服務給的 token 不再使用，算沒有 token。
- `SentOnce`：請求失敗後按 `F5`，會重送同一個 token。這個 token 還沒有得到回應，所以不算第 2 次。
- `ResumeFromService`：同一個觀看頁第 2 次按播放時，從上次停止的位置開始（`docs/design/Y-UI-WATCH.md`）。離開觀看頁後，這個位置就丟掉。重新開啟卡片時，只用卡片的位置。

## 4. 抽象掉什麼

| 項目 | 模型的寫法 |
|---|---|
| 時間 | 只有步驟，沒有秒數。視窗切換一步完成，不寫等待視窗管理器的 1.5 秒與寫檔前的 1 秒。離開全螢幕途中記錯大小的問題（DEF-WINDOW-FS-SIZE，#909）在這段中間過程，這份規格找不到 |
| 網路 | 請求只有「成功」與「失敗」。回應可以在 `F5` 之後才到 |
| 服務的續載回應 | 每頁只寫「有卡片」或「沒有卡片」，token 是 3 個值中任 1 個或沒有。服務可以給重複的 token |
| 標籤 | 第 1 個回應有標籤的 token。切換標籤（Y-HOME-CHIPS）不在模型內 |
| 留言的續載 | 不在模型內。REQ-FML-040 只寫卡片 |
| 位置 | 0～3 的整數，3 是片尾。「片尾前 5 秒以內」寫成「等於片尾」 |
| 服務 | `netflix` 也代表 Disney+。1 次執行只播 1 個服務。另一個服務留下的視窗狀態，用任意的 `settings.json` 開始來代表 |
| 視窗 | 3 種狀態與 2 種大小。位置、最小化、`OMNIPLAY_WINDOW_SIZE` 不寫。離開全螢幕後，視窗管理器回到原本的狀態與大小 |
| 播放 | 廣告、跳轉、音軌、字幕不寫。倒數與「下一集」都是 `PlayNext` |
| license | 只有「持有」與「沒有」。釋放的請求失敗時，也算已經釋放 |
| 租約 | 只有本機原路的 1 個名額。試用的第 2 路、home 的票、到期不寫。`revoke` 等於 `CloseWindow` 之後的 `ReturnLease` |
| 次數 | 載入 2 次，開觀看頁 3 次，執行 1 次，播放 2 次。播放 3 次也通過（第 6 節） |

## 5. 對照表：action 與程式

「規則」表示沒有程式，由角色照文件做。

### 5.1 續載

| action | 對應 |
|---|---|
| `Load` | `src/browse_youtube.rs` 的 `Yt::request`（`more` 是 `false`）與 `Yt::retry` |
| `AskMore` | `src/browse_youtube.rs` 的 `Yt::draw_main` 的 `ask`，再呼叫 `Yt::request`（`more` 是 `true`） |
| `RetryMore` | `src/browse_youtube.rs` 的 `Yt::retry`，`more_failed` 是 `true` |
| `AnswerOk` | `src/browse_youtube.rs` 的 `Yt::poll` 與 `SecState::take_next`。`Read` 是 `src/youtube_catalog.rs` 的 `grid_token` |
| `AnswerFailed` | `src/browse_youtube.rs` 的 `Yt::poll` 的錯誤分支 |

`EndLine` 是 `SecState::ended`。

### 5.2 續播位置

| action | 對應 |
|---|---|
| `OpenCard` | `src/browse_youtube_watch.rs` 的 `Watch::open_in` 與 `resume_start` |
| `PlayPage` | `src/browse_youtube_watch.rs` 的 `Watch::play_now` |
| `PlayChapter` | `src/browse_youtube_watch.rs` 的 `Watch::jump_chapter` |
| `PlayId` | `yt-play <id>` 指令 |
| `StopPlay` | `src/browse.rs` 的 `App::yt_set_position`，再到 `Watch::set_position` |
| `NextVideo` | `src/browse_youtube_watch.rs` 的 `Watch::step` 與 `Watch::next_in_playlist` |
| `LeavePage` | `src/browse_youtube.rs` 的 `Yt::close_watch` |

`OpenPage` 是 `OpenCard` 的共用部分，不是另外的步驟。

### 5.3 播放

| action | 對應 |
|---|---|
| `StartApp` | `src/window_state.rs` 的 `Startup::load`。Netflix 經 `tools/nflease.py` 的 `c_run`。YouTube 不用租約 |
| `ChangeWindow` | `src/window_state.rs` 的 `Tracker::observe` |
| `ToggleBrowse` | 視窗管理器切換全螢幕，再到 `Tracker::observe`。選片畫面的 `F` 由 UX-CSD-TITLEBAR 加入 |
| `ChangeView` | `src/browse.rs` 的 `Model::open_details`，`src/browse_nav.rs` 的 `Model::escape`，`src/browse_youtube.rs` 的 `Yt::open_watch` 與 `Yt::close_watch` |
| `Focus` | 文字輸入框得到或失去焦點 |
| `BrowseQ` | `src/browse.rs` 的 `App::input` 與 `App::yt_input` |
| `PlayStart` | `src/browse.rs` 的 `App::start_play`，`src/window_state.rs` 的 `Tracker::switch` 與 `WindowState::open_with` |
| `GetLicense` | `src/browse.rs` 的 `TrackedLicense::license`。等前 1 個執行緒：`App::pending_done` 與 `retry_work` |
| `StartOk` | `src/browse.rs` 的 `App::poll_start_inner` |
| `StartFail` | `src/browse.rs` 的 `App::play_failed`，或播放器的 E123 錯誤畫面 |
| `StartEsc` | `src/browse.rs` 的 `App::cancel_start` |
| `PendStep` | `src/browse.rs` 的 `Starter`：取消後才到的 engine 由 `orphan` 結束 |
| `PlayF` | `src/ui.rs` 的 `Player::toggle_fullscreen` |
| `OpenMenu` | `src/player_menu.rs` 的 `Player::open_menu` |
| `PlayEsc` | `src/ui.rs` 的 `Player::escape_key` 與 `src/player_menu.rs` 的 `Player::menu_key` |
| `PlayQ` | `src/ui.rs` 的 `Player::quit_key` |
| `PlayBackspace` | `src/player_keys.rs` 的 `BACK` 與 `Act::Back` |
| `BackButton` | `src/ui.rs` 的 `Player::close` |
| `PlayNext` | `src/ui.rs` 的 `Player::close_for_video`，`src/player_next.rs` 的 `Player::take_next`，`src/browse_youtube.rs` 的 `Yt::autoplay_next` |
| `TitleEnd` | `src/ui.rs` 的 `Player::watch_end` 與 `end_step` |
| `PostPlayKey` | `src/ui.rs` 的 `post_play_key` 與 `Player::leave_post_play` |
| `PlayError` | `src/ui.rs` 的 `Player::stopped_on_error` |
| `Restart` | `src/browse.rs` 的 `App::retry_play` 與 `App::reopen_play` |
| `CloseWindow` | `src/browse.rs` 的 `App::on_exit` 與 `App::check_interrupt` |
| `Release` | `src/browse.rs` 的 `finish_engine` |
| `Closed` | `src/browse.rs` 的 `App::end_play`、`after_close`、`Model::after_play`、`App::join_pending` |
| `Grant` | `tools/nflease.py` 的 `grant_local` |
| `ReturnLease` | `tools/nflease.py` 的 `c_return`。播放結束後才歸還是規則：`docs/process/autoflow.md` 第 6.1 節 |

- `FeedNext`、`ResumeNext`、`PlayPart`、`InPlay`、`Must`、`User`、`World` 是分組，不是另外的步驟。
- `Toggle`、`Close`、`DropStart`、`BackView`、`ToPlayer`、`ToBrowse`、`KeepWindow` 是 action 的共用部分。
- `Done` 是正常結束後的空步驟。

## 6. 反例與故意錯誤的設定

### 6.1 反例：不相鄰的重複 token（REQ-FML-040）

`SentCheck = "previous"` 是現在的程式。`SecState::take_next` 只和上一個 token 比較。TLC 回報 `SentOnce` 違反，共 8 個狀態：

| 狀態 | action | 結果 |
|---|---|---|
| 1 | 初始 | 還沒有請求 |
| 2 | `Load` | 送出第 1 頁的請求 |
| 3 | `AnswerOk` | 第 1 頁到了，token 是 1 |
| 4 | `AskMore` | 送出 token 1 |
| 5 | `AnswerOk` | 回應的 token 是 2 |
| 6 | `AskMore` | 送出 token 2 |
| 7 | `AnswerOk` | 回應的 token 是 1。它和上一個 token 2 不同，程式留下它 |
| 8 | `AskMore` | 第 2 次送出 token 1 |

- 每頁都有卡片時，`MAX_EMPTY_PAGES` 也不會停止續載。同樣的卡片會一直加到清單。
- 真的服務有沒有這種回應，還沒有觀察到。
- 修正任務是 DEF-YT-CONT-REPEAT：`SecState` 記住這次載入已經有回應的 token，再收到其中 1 個時停止。
- 反例的 Rust 測試（REQ-FML-005）也在這個任務。合併後，刪除 `player-current.cfg.txt`，更新本節與第 1 節。

### 6.2 播放中歸還租約（REQ-FML-044）

`ReturnCheck = FALSE` 是現在的 `c_return`。它不檢查播放是否還在執行。
TLC 回報 `PlayOnlyWithLease` 違反，共 4 個狀態：初始、`Grant`、`StartApp`、`ReturnLease`。
模型假設角色照規則做，播放結束後才歸還。FORMAL-WORKFLOW（#902）也記錄了這個差異。
修正任務是 TD-NFLEASE-RETURN-CHECK：播放還在執行時，`c_return` 不歸還租約。

### 6.3 故意錯誤的設定

這些設定不是現在的程式。它們確認模型會抓到違反：

| 設定或修改 | TLC 回報違反的項目 |
|---|---|
| `TokenFrom = "last"`（DEF-YT-HOME-MORE 修正前的程式） | `CardTokenOnly` |
| `ResumeFrom = "local"` | `ResumeFromService` |
| `YtEsc = "back"` | `EscYouTube` |
| `ReleaseFirst = FALSE` | `ReleaseBeforeBack` |
| `F5` 之後不丟掉舊的回應 | `OneRequest` |
| 有下一頁時也顯示「沒有更多影片」 | `EndLineWithoutToken` |
| YouTube 用 Netflix 記住的全螢幕開始 | `YouTubeOpensInWindow` |
| 離開全螢幕後大小改變 | `ToggleTwice` |
| YouTube 切全螢幕時寫入播放畫面的狀態 | `YouTubeKeepsMemory` |
| 返回時不還原選片畫面的視窗 | `BrowseWindowBack` |
| 接續下一部時重設視窗 | `NextKeepsWindow` |
| YouTube 全螢幕時，`Esc` 先退出全螢幕，不先關選單 | `EscYouTube` |
| 輸入框有焦點時，`Q` 結束 omniplay | `QKey` |
| Netflix 的 `Backspace` 結束播放 | `BackspaceKey` |
| 直接播放後回到詳細頁 | `BackToOrigin` |
| 前 1 個執行緒還沒結束就要 license | `OneLicense` |
| 結束 omniplay 時不等取消的執行緒 | `ReleaseBeforeBack` |
| 拿掉 `ReturnLease` 的公平性 | `LeaseReturned` |

`MaxPlays = 3` 也通過：92317 個不同的狀態。

## 7. 公平性假設

| 假設 | 意思 |
|---|---|
| `WF_vars(InPlay(PendStep))` | 取消的執行緒最後會結束，拿到的 license 會釋放 |
| `WF_vars(InPlay(Release))` | 結束播放時，釋放 license 的步驟最後會完成 |
| `WF_vars(InPlay(Closed))` | 釋放後，畫面最後會回來 |
| `WF_vars(InPlay(CloseWindow))` | 執行 omniplay 的人最後會結束它 |
| `WF_vars(InPlay(ReturnLease))` | 持有租約的人在 omniplay 結束後會歸還 |

- 使用者的其他按鍵、服務的回應、播放失敗沒有公平性假設。它們可能發生，也可能不發生。
- 續載與續播位置只有安全性質，不需要公平性假設。
