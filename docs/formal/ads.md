# YouTube 廣告的形式化規格（FORMAL-ADS、FORMAL-ADS-MIDROLL）

- 規格：`docs/formal/ads.tla`。
- 模型設定：`docs/formal/ads.cfg`。它用修正後的 3 個行為。CI 執行它。
- main 現在的行為：`docs/formal/ads-current.cfg.txt`。預期違反 REQ-FML-030 與 033，CI 不執行它。
- 需求：`docs/requirements/formal.md` 的 REQ-FML-001～006、REQ-FML-030～036。REQ-FML-033 含 (b) 與 (c)，034 含 (a)～(d)。
- 決定：lead 決定 225、239、240。建模的範圍見 `wt/lead-build/lead-formal-ads.md`。
- 對照的程式：57dfbc13（Y-ADS-MIDROLL 合併後）。

## 1. 結論

| 模型設定 | 結果 |
|---|---|
| `ads.cfg` | 全部性質通過 |
| `ads-current.cfg.txt`（main 現在的行為） | 違反 REQ-FML-030。反例在第 6.1 節 |
| `ads.cfg`，只有 `NextChecksError` 改成 `FALSE` | 違反 REQ-FML-033。反例在第 6.2 節 |
| `ads.cfg`，只有 `StopAtBreak` 改成 `FALSE` | 違反 REQ-FML-033 (c)。反例在第 6.3 節 |

main 和 REQ 有 3 個不一致：

1. 清單沒有列出的片頭廣告：正片階段丟掉它的分段，再播正片（`Unlisted = "drop"`）。Y-ADS-UNLISTED（#871）會修正。
2. 廣告失敗後，使用者按 `Enter` 略過，正片會開始播（`NextChecksError = FALSE`）。片中廣告也有這個問題。修正任務是 DEF-YT-AD-FAIL-SKIP（#954，lead 決定 240）。
3. 重新取得的回應加了片中位置，而且這個時段要停止時，正片會播過這個位置（`StopAtBreak = FALSE`）。還沒有修正任務，交 lead 判斷。

其他部分照 main 的狀態機寫，性質都通過。片中廣告的 REQ-FML-033 (b) 沒有找到不一致。第 6.5 節列出讀程式時看到、但不在模型裡的差異。

## 2. 執行

本機用 `tla2tools.jar` v1.7.4。sha256 是 `936a262061c914694dfd669a543be24573c45d5aa0ff20a8b96b23d01e050e88`。jar 檔不提交。

在 repo 的根目錄執行：

```bash
java -cp tla2tools.jar tlc2.TLC -workers 2 -metadir "$(mktemp -d)" -config docs/formal/ads.cfg docs/formal/ads.tla
```

結果是 585671 個不同的狀態，本機用 105 s（CI 限時 5 分鐘）。CI 的 TLC 步驟會自動找到 `ads.cfg`，不用改 workflow 檔。

重現反例（TLC 只讀副檔名是 `.cfg` 的檔，所以先複製）：

```bash
d=$(mktemp -d)
cp docs/formal/ads-current.cfg.txt "$d/current.cfg"
java -cp tla2tools.jar tlc2.TLC -workers 2 -metadir "$d" -config "$d/current.cfg" docs/formal/ads.tla
```

這個設定先找到第 6.1 節的反例。要找其他反例時，改成複製 `ads.cfg`，再改 1 個常數：

- 第 6.2 節：把 `NextChecksError` 改成 `FALSE`。
- 第 6.3 節：把 `StopAtBreak` 改成 `FALSE`。

## 3. 性質與 REQ 的對照

| REQ | 內容 | 模型設定的項目 | 對應的 REQ |
|---|---|---|---|
| REQ-FML-030 | 廣告結束前，正片的分段不交給 engine | `VideoAfterAds` | REQ-YT-080 |
| REQ-FML-030 | 清單沒有列出的廣告也算片頭廣告 | `UnlistedIsAnAd` | REQ-YT-080、決定 218 |
| REQ-FML-031 | 每則廣告都播完，或使用者按了略過 | `NoAdLeftOut` | REQ-YT-022 |
| REQ-FML-032 | 略過時間到了才能略過 | `SkipAfterItsTime` | REQ-YT-081 |
| REQ-FML-032 | 略過後不播下一則廣告 | `NoAdAfterSkip` | REQ-YT-081 |
| REQ-FML-033 (a) | 失敗後，沒有正片的分段交給 engine | `NoVideoAfterFailure` | REQ-YT-028、083、084 |
| REQ-FML-033 (a) | 失敗後，播放會停止 | `FailureStops` | REQ-YT-028、083、084 |
| REQ-FML-033 (b) | 片中廣告期間正片不動，廣告後從停住的位置接著播 | `VideoWaits` | REQ-YT-083 (2) |
| REQ-FML-033 (b) | 有廣告的時段，只有廣告播完或略過後才算播過 | `BreakAdsPlay` | REQ-YT-083 (2) |
| REQ-FML-033 (b) | 到了有廣告的片中位置，正片不再往前播 | `StopsForAds` | REQ-YT-083 (2) |
| REQ-FML-033 (c) | 不能播的時段答案是停止，它的廣告都不播 | `BadBreakHasNoAds` | REQ-YT-028、083 |
| REQ-FML-033 (c) | 正片不播過不能播的時段 | `NoPlayPastBadBreak` | REQ-YT-028、083 |
| REQ-FML-033 (c) | 正片到了不能播的時段時，可以停止 | `BadBreakStops` | REQ-YT-028、083 |
| REQ-FML-034 | 同一個時間位置最多詢問 1 次 | `AskOnce` | REQ-YT-083 |
| REQ-FML-034 | 有答案以前，不給超過這個位置的分段 | `BreakHolds` | REQ-YT-083 |
| REQ-FML-034 (c) | 只有預測時照常播放 | `ForecastPlaysOn` | REQ-YT-083 |
| REQ-FML-034 (d) | 正片階段才出現的片頭位置不詢問 | `NoLateStartAsk` | REQ-YT-083、決定 240 |
| REQ-FML-035 | 正片最後會開始播，片中廣告後也會再開始 | `VideoStarts` | REQ-YT-080 |
| REQ-FML-036 | 廣告期間不能跳轉 | `SeekBlockedInAd` | REQ-YT-081 |

- `TypeOK` 檢查變數的型別，沒有對應的 REQ。
- 列在 `PROPERTIES` 的項目，除了 `FailureStops` 與 `VideoStarts`，都比較 1 個步驟的前後。它們是安全性質，不需要公平性假設。
- `NoAdLeftOut` 與 `UnlistedIsAnAd` 在 engine 拿到第 1 個正片分段時檢查。片頭與每個片中時段之後各檢查 1 次。
- 3 個性質一起檢查 REQ-YT-083 驗收 (8)（跳過片中位置）。`BreakHolds` 擋住跳到的分段，`BreakAdsPlay` 確認廣告播完，`VideoWaits` 確認從跳到的位置接著播。
- `BadBreakStops` 確認 `BreakStops` 可以發生。`WF_vars(BreakStops)` 使它最後會發生，除非使用者跳回前面。
- `NoLateStartAsk` 從正片階段開始檢查，比 (d) 的「正片開始播以後」早。程式在這 2 個時間都不詢問。
- 只有 `FailureStops` 與 `VideoStarts` 是 liveness。
- `watched`、`pressed`、`asks`、`broken`、`started`、`late`、`bad` 記錄發生的事，給性質使用。只有 2 個也用在 action 的條件：`UnlistedAd` 讀 `pressed`（第 6.1 節），`PlayVideo`、`SeekVideo`、`GiveVideo` 讀 `started`。
- `SeekBlockedInAd` 檢查廣告的位置等於播放過的長度。跳轉改變位置時，2 個值就不同。
- 正常結束的狀態是 `stage = "over"`。其他狀態沒有下一步時，TLC 回報死結。

`Over(n)` 的意思：第 n 則廣告播完，或使用者略過了它或它前面的 1 則。

## 4. 抽象掉什麼

| 項目 | 模型的寫法 |
|---|---|
| 時間 | 只有步驟，沒有秒數。監看執行緒的 250 ms 寫成 `AdMissing` 與 `AdWatch` 2 個步驟 |
| 網路 | 分段只有「到了」與「沒有到」。`ad_break` 的重試不寫：`Ask` 是 1 次詢問，結果是 `Verdict` 的 3 種答案：照常播、播廣告、停止 |
| 廣告 | 片頭 0～2 則，每個片中時段 1～2 則，每則 2 個分段，略過時間是 1 或沒有。清單沒有列出的廣告最多再加 1 則 |
| 正片 | 3 個分段，從 0 或 2 開始。片中位置是 1、2，各自可有可無 |
| 片中位置 | 位置在 2 個分段的交界。程式的位置可以在分段中間：`MidrollGate::pass` 放行含有這個位置的分段，`MidrollGate::reached` 在位置到了時停止。模型沒有這個分段 |
| 片中的時間 | `AskAhead` 在前 1 個位置詢問（程式是前 10 s）。`AtHeld` 是分段開頭前 1 個位置以內（程式是 2 s）。接續的 1 s 規則不寫：模型的位置是整數，停住的位置就是接續的位置 |
| 片中的廣告清單 | 答案只記「有廣告」。清單在 `BreakAds` 才選。這樣狀態較少 |
| `ad_break` 的內容 | 3 個布林值：有實際廣告、有不能播的廣告、有不認得的項目（包含回應裡有其他時段）。`None` 是沒有答案 |
| 選片畫面 | 沒有接收者（#951 合併前）。`Answer` 的 `receiver` 是 `FALSE` 時，實際廣告的答案是停止。模型不限制同一部影片只用 1 種值，所以包含 `yt-play` 與選片畫面的行為 |
| 播放結束 | `End` 把其他變數改回初始值。第 1 個正片分段交給 engine 時，`GiveVideo` 清掉已經結束的廣告。這 2 個寫法只減少狀態 |
| 軌 | 影片與聲音合成 1 個。同一個位置有 2 個軌在等時，程式的 `Answer::Asked` 擋住第 2 次詢問，模型用 `asked` 狀態代表 |
| `player` 回應 | 只寫結果：可以播的廣告清單、不能播、只有預測、片頭的位置 |
| 重新取得回應 | 最多 1 次（程式是 2 次）。廣告階段只換 1 則廣告，正片階段只加 1 個片中位置，或出現片頭的位置。則數不同或取得失敗算 `FatalStop` |
| 正片的分段 | 廣告期間最多先收 1 個。跳轉後不重收 |
| 起點與片中位置 | 正片階段開始時才選。這樣狀態較少，廣告階段不使用它們 |
| 解碼失敗 | 廣告播到最後時，錯誤與「播完」可以在同一輪出現。模型允許 `AdDecodeFails` 之後發生 `AdEnd` |
| 不寫的項目 | 暫停、`pings`、控制列的文字、片尾的 `ad_break`、格式選擇、正片自己的錯誤、接續下一部影片 |

## 5. 對照表：action 與程式

### 5.1 開始

| action | 對應 |
|---|---|
| `OpenAds` | `src/youtube_play.rs` 的 `prepare`、`parse_player_ads`、`playable_ads`，`src/youtube_ads.rs` 的 `parse_placements` |
| `OpenBad` | `src/youtube_play.rs` 的 `playable_ads` 回傳 `Error::Ads` |
| `AskStart` | `src/youtube_play.rs` 的 `prepare`（`ads_from_break`）與 `AdBreaks::before_video` |
| `AnswerStart` | `AdBreaks::before_video` 回傳廣告，或空的清單 |
| `AnswerStartBad` | `AdBreaks::before_video` 回傳 `Error::Ads`。沒有回應：`post_twice` 回傳 `None` |

### 5.2 廣告階段

| action | 對應 |
|---|---|
| `NextStage` | `src/bin/omniplay/commands/yt_play.rs` 的 `StageCtx::start_next` 與 `next_queued`。選片畫面是 `src/browse.rs` 的 `next_stage` 與 `stage_work` |
| `NextStage`（片中廣告後的正片） | `StageCtx::resumed`，`src/youtube_play.rs` 的 `Midrolls::resume`，`src/youtube_ads.rs` 的 `MidrollGate::played` 與 `wrap_from` |
| `RecvAd` | `src/youtube_media.rs` 的 `Inner::route` 與 `finish_segment`。片中廣告的串流由 `AdAdder::add` 加進 `SabrMedia` |
| `PlayAd` | `src/youtube_ads.rs` 的 `AdRun::observe` 與 `AdPlayer::on_position` |
| `AdEnd` | `src/ui.rs` 的 `Player::watch_end` 與 `end_ad_stage`，`src/youtube_ads.rs` 的 `AdRun::stage_ended` 與 `AdPlayer::complete` |
| `Skip` | `src/player_skip.rs` 的 `ad_skip_pass`（`Enter`）、`draw_ad_skip`（按鈕）、`ad_skip`，`src/youtube_ads.rs` 的 `AdPlayer::skip` |
| `SeekAd` | `src/ui.rs` 的 `Player::seek_to` 與 `ad_blocks_seek`，`src/player_keys.rs` 的 `blocked_by_ad` |
| `AdMissing` | `src/engine.rs` 的 `net_error` |
| `AdWatch` | `yt_play.rs` 的 `watch_ad_stage`，`src/browse.rs` 的 `watch_ad` |
| `AdStopped` | `src/ui.rs` 的 `Player::pass`（`playback over; closing`），`src/browse.rs` 的 `end_play` |
| `AdDecodeFails` | `src/engine.rs` 的 `Shared::fail`，`src/ui.rs` 的 `error_text` |
| `FatalStop` | `src/youtube_media.rs` 的 `Stop::Fatal`：`CuepointList`（SSAP）、`unsupported`、`index_of` 失敗、`Inner::reload` 的 `Error::Ads` |
| `UnlistedAd` | `src/youtube_media.rs` 的 `Inner::apply`（`ads stop: unknown-video segment`）與 `Inner::route` |
| `ReloadAd` | `src/youtube_play.rs` 的 `Reload::run`，`src/youtube_media.rs` 的 `State::replace_ads`，`src/youtube_ads.rs` 的 `AdPlayer::replace` |

### 5.3 正片

| action | 對應 |
|---|---|
| `ReloadBreak` | `src/youtube_play.rs` 的 `Reload::run`，`src/youtube_ads.rs` 的 `MidrollGate::add` |
| `ReloadStart` | `src/youtube_play.rs` 的 `Reload::run`（log 是 `new break before the video: not asked for`） |
| `RecvVideo` | `src/youtube_media.rs` 的 `finish_segment`。廣告期間放進 `ahead` |
| `GiveVideo` | `src/youtube_ads.rs` 的 `GatedTrack::segment` 與 `MidrollGate::pass`，`src/youtube_media.rs` 的 `SabrTrack::segment` |
| `Ask` | `MidrollGate::pass` 把 `Answer::None` 改成 `Answer::Asked`，再呼叫 `MidrollGate::resolve` |
| `AskAhead` | `MidrollGate::ask_ahead`，由 `MidrollGate::watch` 的執行緒呼叫 |
| `Answer`（只有預測） | `src/youtube_play.rs` 的 `AdBreaks::during_video` 回傳 `BreakVerdict::PlayOn` |
| `Answer`（播廣告） | `during_video` 回傳 `BreakVerdict::Ads`，`Midrolls::take` 與 `Midrolls::build` 準備串流，`MidrollGate::resolve` 記下 `Answer::Ads` |
| `Answer`（停止） | `during_video` 回傳 `BreakVerdict::Stop`，或 `resolve` 找不到接收者，或 `Midrolls::take` 回傳 `false` |
| `BreakStops` | `MidrollGate::pass` 回傳 `MIDROLL_MSG`。第 2 個條件（`StopAtBreak`）是修正後的行為，main 沒有 |
| `BreakAds` | `MidrollGate::reached` 與 `Midrolls::due`，`yt_play.rs` 的 `StageCtx::video_link` 與 `at_break`，`src/ui.rs` 的 `Player::set_stage_over` 與 `Player::pass` |
| `PlayVideo` | `src/engine.rs` 的 `View::tick`。`Player::pass` 不畫位置到了以後的影格 |
| `SeekVideo` | `src/ui.rs` 的 `Player::seek_to`，`GatedTrack::begin` |
| `VideoEnd` | `src/ui.rs` 的 `Player::watch_end` |
| `Leave` | `src/ui.rs` 的 `Player::close`，`src/browse.rs` 的 `end_play` |

- `Opens`、`Answers`、`Asks`、`MidAnswers`、`MidAds` 是分組，不是另外的步驟。
- `Stop`、`End`、`TakeAds`、`SendAsk` 是 action 的共用部分。
- `Done` 是正常結束後的空步驟。

## 6. 反例與故意錯誤的設定

### 6.1 清單沒有列出的片頭廣告（REQ-FML-030）

`Unlisted = "drop"` 是 main 現在的行為。TLC 回報 `UnlistedIsAnAd` 違反，共 6 個狀態：

| 狀態 | action | 結果 |
|---|---|---|
| 1 | 初始 | 服務會在正片前送 1 則清單沒有列出的廣告 |
| 2 | `OpenAds` | 回應只有預測，廣告清單是空的 |
| 3 | `NextStage` | 正片階段開始 |
| 4 | `UnlistedAd` | 廣告的分段到了。`route` 不給它軌，分段丟掉 |
| 5 | `RecvVideo` | 正片的分段到了 |
| 6 | `GiveVideo` | 正片開始播，廣告沒有播 |

- 廣告階段收到這種分段時，main 會停止。這符合 REQ-FML-033。
- 修正任務是 Y-ADS-UNLISTED（#871）。反例的 Rust 測試（REQ-FML-005）也在這個任務。
- `Unlisted = "play"` 把它當成 1 則沒有略過時間的廣告。使用者已經略過前面的廣告時，模型不播它，因為它屬於同一個時段（REQ-YT-081）。#871 要確認這個解讀。

### 6.2 廣告失敗後按 `Enter`（REQ-FML-033）

片頭廣告與片中廣告用同一段程式，所以 2 種都有這個問題。

`NextChecksError = FALSE` 是 main 現在的行為。TLC 回報 `NoVideoAfterFailure` 違反，共 10 個狀態。
失敗是解碼失敗時，順序如下（把 `AdMissing` 關掉後得到）：

| 狀態 | action | 結果 |
|---|---|---|
| 1 | 初始 | |
| 2 | `OpenAds` | 有可以略過的片頭廣告 |
| 3 | `NextStage` | 廣告階段開始 |
| 4 | `RecvAd` | 廣告的分段到了 |
| 5 | `PlayAd` | 播過略過時間 |
| 6 | `AdDecodeFails` | 解碼失敗，畫面顯示 `ADS_MSG` |
| 7 | `Skip` | 使用者按 `Enter`。`AdRun::skip` 成功，階段結束 |
| 8 | `NextStage` | 沒有檢查上 1 個 engine 的錯誤，正片階段開始 |
| 9 | `RecvVideo` | 正片的分段到了 |
| 10 | `GiveVideo` | 正片開始播 |

程式的原因：

- `src/ui.rs` 的 `Player::pass` 先呼叫 `skip_pass`，再檢查 `view.error()`。所以錯誤畫面顯示時，`ad_skip_pass` 仍然接受 `Enter`。按鈕沒有這個問題，因為錯誤畫面不畫按鈕。
- `StageCtx::start_next` 只檢查 `ad_failed`。`src/browse.rs` 的 `next_stage` 只檢查 `failed`。`failed` 只由網路錯誤的監看執行緒設定，解碼失敗不會設定它。
- `StageCtx::stage_over` 收到 engine 的錯誤時會設定 `ad_failed`（#864 加的），但只在 `phase` 還是 `Ad` 時。`AdRun::skip` 已經把 `phase` 改成 `Content`，所以按 `Enter` 的路徑不會設定它。

同一個原因還有 2 種情況：

- 分段收不到：網路錯誤出現後，監看執行緒最多 250 ms 才設定 `ad_failed`。這段時間按略過，正片會開始。這是 TLC 找到的第 1 個反例，第 6 個狀態是 `AdMissing`。
- 錯誤和「播完」在同一輪出現：選片畫面的正片或下一則廣告會開始。`yt-play` 在 #864 修正了這個情況。

`State::fatal`（SSAP、格式不支援、清單不合）沒有這個問題。連線記住錯誤，下 1 個 engine 載入時也會失敗。

`yt-play` 的錯誤畫面 3 s 後關閉（`ERROR_EXIT_AFTER`），所以要在這段時間按 `Enter`。選片畫面沒有這個限制。

修正任務是 DEF-YT-AD-FAIL-SKIP（#954）。做法是開始下一個階段前，檢查上 1 個 engine 的錯誤與網路錯誤。有錯誤時停止。
這個反例來自模型與讀程式，沒有用執行檔重現。Rust 測試（REQ-FML-005）放在修正任務，因為現在的程式不會通過它。

### 6.3 重新取得的回應加了片中位置（REQ-FML-033 (c)）

`StopAtBreak = FALSE` 是 main 現在的行為。TLC 回報 `NoPlayPastBadBreak` 違反，共 12 個狀態：

| 狀態 | action | 結果 |
|---|---|---|
| 1～3 | 初始、`OpenAds`、`NextStage` | 正片階段開始，回應沒有片中位置 |
| 4～7 | `RecvVideo`、`GiveVideo`，各 2 次 | engine 已經拿到第 0、1 個分段 |
| 8 | `PlayVideo` | 正片播到位置 1 |
| 9 | `ReloadBreak` | 重新取得的回應有片中位置 1 |
| 10 | `Ask` | 詢問 `ad_break` |
| 11 | `Answer` | 有不能播的廣告、不認得的項目，或沒有答案。答案是停止 |
| 12 | `PlayVideo` | 正片播過位置 1 |

程式的原因：

- `MidrollGate::pass` 只在 engine 要下一個分段時回傳錯誤。engine 在重新取得回應前拿到的分段會照常播。
- `MidrollGate::reached` 只檢查 `Answer::Ads`，不檢查 `Answer::Stop`。

影響：

- 正片最多播完 engine 已經拿到的分段，然後停止。沒有新的正片分段交給 engine。
- engine 已經拿到最後 1 個分段時，不會再要分段。正片會播到結束，不會停止。
- 只有播放中重新取得回應，而且回應加了新的片中位置時才發生。第 1 次回應就有的位置沒有這個問題，因為 `pass` 會先擋住分段。

`StopAtBreak = TRUE` 的行為：位置到了答案是停止的時段時，播放立刻停止。
這個反例來自模型與讀程式，沒有用執行檔重現。

### 6.4 故意錯誤的設定

這些修改不是現在的程式。它們確認模型會抓到違反：

| 對 `ads.tla` 的修改 | TLC 回報違反的項目 |
|---|---|
| 廣告階段也給正片的分段 | `VideoAfterAds` |
| 第 1 則廣告播完就播正片 | `NoAdLeftOut` |
| 略過不檢查時間 | `SkipAfterItsTime` |
| 略過後播下一則廣告 | `NoAdAfterSkip` |
| 廣告期間的跳轉改變位置 | `SeekBlockedInAd` |
| 重新取得回應時，換掉正在播的廣告 | `SeekBlockedInAd` |
| 重新取得回應後，清掉已有的答案 | `AskOnce` |
| 正片階段重新取得回應後，詢問片頭的位置 | `NoLateStartAsk` |
| 沒有答案就給超過片中位置的分段 | `BreakHolds` |
| 只有預測時也停止 | `ForecastPlaysOn` |
| 片中廣告後，正片從片中位置接著播，不從跳到的位置 | `VideoWaits` |
| 跳過片中位置時，把這個時段當成播過 | `BreakAdsPlay` |
| 廣告播完後，同一個時段再詢問 1 次 | `BreakAdsPlay` |
| 到了有廣告的片中位置，正片繼續播 | `StopsForAds` |
| 答案是播廣告時，放行片中位置以後的分段 | `BreakHolds` |
| 有不能播的廣告時，照樣播其他廣告 | `BadBreakHasNoAds` |
| `ad_break` 沒有答案時照常播放 | `BadBreakHasNoAds` |
| 答案是停止時不停止 | `BadBreakStops` |
| 拿掉 `MidAds` 的公平性 | liveness（`VideoStarts`） |
| 拿掉 `AdWatch` 的公平性 | liveness（`FailureStops` 或 `VideoStarts`） |
| 拿掉 `RecvAd` 的公平性 | liveness（`FailureStops` 或 `VideoStarts`） |

### 6.5 模型沒有寫的差異

下面 3 點來自讀程式，不是 TLC 的反例。lead 決定 240 已經處理第 1、2 點：

1. 選片畫面，廣告的分段收不到：`watch_ad` 停止 engine，播放器用 `ended` 關閉，`end_play` 沒有顯示 `AD_FAILED_MSG`。播放清單有下一部時，`end_play` 會接著播下一部，因為 `finish_engine` 不把網路錯誤算成失敗。REQ-YT-084 要求提示錯誤。由 DEF-YT-AD-FAIL-SKIP（#954）修正。
2. 回應有 2 個片頭的位置，而且時間相同時，`prepare` 會各問 1 次。`MidrollGate::add` 會去掉相同的片中位置，片頭沒有這個檢查（REQ-FML-034）。還沒有觀察到這種回應。由 Y-ADS-2B-FOLLOW（#878）修正。
3. 第 6.3 節的情況，但答案是播廣告。`ad_break` 回應較慢時，正片可能先播過這個位置。廣告會晚一點播，但不會少播。超過 1 s 時，正片從停住的位置接著播。模型允許這個順序，性質都通過。

正片階段重新取得的回應第 1 次出現片頭的位置時，程式不詢問。lead 決定 240 第 3 點 (c) 維持現狀，因為片頭廣告的時間已過。模型用 `ReloadStart` 與 `NoLateStartAsk` 檢查它（REQ-FML-034 (d)）。

## 7. 公平性假設

| 假設 | 意思 |
|---|---|
| `WF_vars(Opens)`、`WF_vars(Answers)`、`WF_vars(MidAnswers)` | `player` 與 `ad_break` 的請求最後會有結果，失敗也算 |
| `WF_vars(RecvAd)`、`WF_vars(UnlistedAd)`、`WF_vars(RecvVideo)` | 服務最後會送達分段（REQ-FML-035） |
| `WF_vars(NextStage)`、`WF_vars(PlayAd)`、`WF_vars(AdEnd)`、`WF_vars(PlayVideo)`、`WF_vars(VideoEnd)` | 播放器會繼續播，播完後會開始下一個階段 |
| `WF_vars(AdWatch)`、`WF_vars(AdStopped)` | 監看執行緒最後會看到網路錯誤，並停止播放 |
| `WF_vars(GiveVideo)`、`WF_vars(Asks)` | engine 會繼續要正片的分段，片中位置最後會詢問 |
| `WF_vars(BreakStops)`、`WF_vars(MidAds)` | 到了片中位置時，播放器最後會停止，或開始播廣告 |

- 使用者的按鍵、失敗、重新取得回應沒有公平性假設。它們可能發生，也可能不發生。
- `VideoStarts` 的意思：正片最後會開始（片中廣告後會再開始），或廣告失敗，或播放已經結束。
- 模型沒有暫停。使用者暫停廣告後不再繼續時，正片不會開始。
