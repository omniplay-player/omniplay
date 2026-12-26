# YouTube 廣告的形式化規格（FORMAL-ADS、FORMAL-ADS-MIDROLL、FORMAL-ADS-NOWAIT、DEF-YT-SKIP-UNLISTED、DEF-YT-SKIP-UNLISTED-MID）

- 規格：`docs/formal/ads.tla`。
- 模型設定：`docs/formal/ads.cfg`。CI 執行它。
- main 現在的行為：`docs/formal/ads-current.cfg.txt`。它的值和 `ads.cfg` 相同，預期全部通過。CI 不執行它。
- 需求：`docs/requirements/formal.md` 的 REQ-FML-001～006、REQ-FML-030～036。REQ-FML-033 含 (b) 與 (c)，034 含 (a)～(d)。
- 決定：lead 決定 225、239、240、242、245。建模的範圍見 `wt/lead-build/lead-formal-ads.md`。
- 對照的程式：6af63b38（DEF-YT-SKIP-UNLISTED-MID）。

## 1. 結論

| 模型設定 | 結果 |
|---|---|
| `ads.cfg` | 全部性質通過 |
| `ads-current.cfg.txt`（main 現在的行為） | 全部性質通過 |

TLC 沒有找到 main 違反性質的反例。以前的反例都已經修正，見第 6.1～6.3 節。

第 6.5 節列出讀程式時看到、但不在模型裡的差異。

## 2. 執行

本機用 `tla2tools.jar` v1.7.4。sha256 是 `936a262061c914694dfd669a543be24573c45d5aa0ff20a8b96b23d01e050e88`。jar 檔不提交。

在 repo 的根目錄執行：

```bash
java -cp tla2tools.jar tlc2.TLC -workers 2 -metadir "$(mktemp -d)" -config docs/formal/ads.cfg docs/formal/ads.tla
```

結果是 370607 個不同的狀態，本機用 71 s（CI 限時 5 分鐘）。CI 的 TLC 步驟會自動找到 `ads.cfg`，不用改 workflow 檔。

檢查 main 現在的行為（TLC 只讀副檔名是 `.cfg` 的檔，所以先複製）：

```bash
d=$(mktemp -d)
cp docs/formal/ads-current.cfg.txt "$d/current.cfg"
java -cp tla2tools.jar tlc2.TLC -workers 2 -metadir "$d" -config "$d/current.cfg" docs/formal/ads.tla
```

結果也是 370607 個不同的狀態，全部通過。main 又和模型不同時，在這個檔改 main 的值。

## 3. 性質與 REQ 的對照

| REQ | 內容 | 模型設定的項目 | 對應的 REQ |
|---|---|---|---|
| REQ-FML-030 | 廣告結束前，正片的分段不交給 engine | `VideoAfterAds` | REQ-YT-080 |
| REQ-FML-030 | 正片開始前收到清單外的影片 id 時，播放停止 | `UnlistedStops` | REQ-YT-080、決定 245 |
| REQ-FML-030（例外） | 使用者略過這個時段（片頭或片中）後收到清單外的影片 id 時，播放不停止，接著播正片 | `UnlistedAfterSkip`、`VideoStarts` | REQ-YT-081 |
| REQ-FML-030（例外） | 沒有略過這個時段時，不套用例外。其他時段的略過不算 | `DropsOnlyAfterSkip` | REQ-YT-081 |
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
- `UnlistedStops` 檢查停止。`NoVideoAfterFailure` 檢查停止後沒有正片的分段交給 engine。2 個性質都是 invariant，合起來是 REQ-FML-030 的後半。
- `NoAdLeftOut` 在 engine 拿到第 1 個正片分段時檢查。片頭與每個片中時段之後各檢查 1 次。
- 3 個性質一起檢查 REQ-YT-083 驗收 (8)（跳過片中位置）。`BreakHolds` 擋住跳到的分段，`BreakAdsPlay` 確認廣告播完，`VideoWaits` 確認從跳到的位置接著播。
- `BadBreakStops` 確認 `BreakStops` 可以發生。`WF_vars(BreakStops)` 使它最後會發生，除非使用者跳回前面。
- `NoLateStartAsk` 從正片階段開始檢查，比 (d) 的「正片開始播以後」早。程式在這 2 個時間都不詢問。
- 只有 `FailureStops` 與 `VideoStarts` 是 liveness。
- `watched`、`pressed`、`asks`、`broken`、`started`、`late`、`bad` 記錄發生的事，給性質使用。只有 `started` 也用在 action 的條件：`PlayVideo`、`SeekVideo`、`GiveVideo` 讀它。
- `SeekBlockedInAd` 檢查廣告的位置等於播放過的長度。跳轉改變位置時，2 個值就不同。
- 正常結束的狀態是 `stage = "over"`。其他狀態沒有下一步時，TLC 回報死結。

`Over(n)` 的意思：第 n 則廣告播完，或使用者略過了它或它前面的 1 則。

## 4. 抽象掉什麼

| 項目 | 模型的寫法 |
|---|---|
| 時間 | 只有步驟，沒有秒數。監看執行緒的 250 ms 寫成 `AdMissing` 與 `AdWatch` 2 個步驟 |
| 網路 | 分段只有「到了」與「沒有到」。`ad_break` 的重試不寫：`Ask` 是 1 次詢問，結果是 `Verdict` 的 3 種答案：照常播、播廣告、停止 |
| 廣告 | 片頭 0～2 則，每個片中時段 1～2 則，每則 2 個分段，略過時間是 1 或沒有 |
| 清單外的影片 id | `UnlistedAd` 在廣告階段、正片階段、廣告結束後到下一個階段開始前都可能發生，也可能不發生。變數 `unl` 記錄正片是不是已經開始，`skipped` 記錄使用者是不是略過了這個時段。略過後，或正片開始後的正片階段，會丟掉分段，沒有變數改變 |
| 正片 | 3 個分段，從 0 或 2 開始。片中位置是 1、2，各自可有可無 |
| 片中位置 | 位置在 2 個分段的交界。程式的位置可以在分段中間：`MidrollGate::pass` 放行含有這個位置的分段，`MidrollGate::reached` 在位置到了時停止。模型沒有這個分段 |
| 片中的時間 | `AskAhead` 從前 1 個位置開始詢問（程式是前 10 s），也詢問已經過了的位置。`AtHeld` 是分段開頭前 1 個位置以內（程式是 2 s）。接續的 1 s 規則不寫：模型的位置是整數，停住的位置就是接續的位置 |
| 2 個片中時段同時到了 | 程式的 `MidrollGate::reached` 選較早的時段。模型的 `BreakAds` 與 `BreakStops` 各自選，所以比程式寬 |
| 片中的廣告清單 | 答案只記「有廣告」。清單在 `BreakAds` 才選。這樣狀態較少 |
| `ad_break` 的內容 | 3 個布林值：有實際廣告、有不能播的廣告、有不認得的項目（包含回應裡有其他時段）。`None` 是沒有答案。片中的回應只有播放器外的項目或廣告的控制項時（決定 243），3 個值都是 `FALSE`，和只有預測相同 |
| 選片畫面 | 和 `yt-play` 一樣有接收者（`Midrolls::enable`）。`Answer` 的 `receiver` 是 `FALSE` 時，沒有接收者，或接收者不能準備串流。實際廣告的答案是停止 |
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
| `NextStage` | `src/bin/omniplay/commands/yt_play.rs` 的 `StageCtx::start_next`、`next_queued`、`stage_over` 與 `stage_failure`。選片畫面是 `src/browse.rs` 的 `next_stage` 與 `stage_work` |
| `NextStage`（片中廣告後的正片） | `StageCtx::resumed`，`src/youtube_play.rs` 的 `Midrolls::resume`，`src/youtube_ads.rs` 的 `MidrollGate::played` 與 `wrap_from` |
| `RecvAd` | `src/youtube_media.rs` 的 `Inner::route` 與 `finish_segment`。片中廣告的串流由 `AdAdder::add` 加進 `SabrMedia` |
| `PlayAd` | `src/youtube_ads.rs` 的 `AdRun::observe` 與 `AdPlayer::on_position` |
| `AdEnd` | `src/ui.rs` 的 `Player::watch_end` 與 `end_ad_stage`，`src/youtube_ads.rs` 的 `AdRun::stage_ended` 與 `AdPlayer::complete` |
| `Skip` | `src/player_skip.rs` 的 `ad_skip_pass`（`Enter`）、`draw_ad_skip`（按鈕）、`ad_skip`，`src/ui.rs` 的 `Player::ad_view` 與 `ad_error`（有錯誤時不能略過），`src/youtube_ads.rs` 的 `AdPlayer::skip` |
| `SeekAd` | `src/ui.rs` 的 `Player::seek_to` 與 `ad_blocks_seek`，`src/player_keys.rs` 的 `blocked_by_ad` |
| `AdMissing` | `src/engine.rs` 的 `net_error` |
| `AdWatch` | `yt_play.rs` 的 `watch_ad_stage`，`src/browse.rs` 的 `watch_ad` 與 `watch_ad_with` |
| `AdStopped` | `src/ui.rs` 的 `Player::pass`（`playback over; closing`），`src/browse.rs` 的 `end_play` |
| `AdDecodeFails` | `src/engine.rs` 的 `Shared::fail`，`src/ui.rs` 的 `error_text` |
| `FatalStop` | `src/youtube_media.rs` 的 `Stop::Fatal`：`CuepointList`（SSAP）、`unsupported`、`index_of` 失敗、`Inner::reload` 的 `Error::Ads` |
| `UnlistedAd` | `src/youtube_media.rs` 的 `Inner::apply`：`video_class` 是 `unknown` 時，回傳 `Stop::Fatal`（`ADS_MSG`），log 是 `unlisted_line`（`unlisted ad: stop`）。條件是 `State::unlisted_stops`，它讀 `State::video_given` 與 `State::skipped`。`State::skipped` 是最後載入的廣告所屬時段的旗標，由 `SabrMedia::set_skipped`（片頭）與 `AdAdder::add_break`（片中）給。在 2 個階段之間，`State::active` 還是上 1 則廣告。見第 6.1 節 |
| `ReloadAd` | `src/youtube_play.rs` 的 `Reload::run`，`src/youtube_media.rs` 的 `State::replace_ads`，`src/youtube_ads.rs` 的 `AdPlayer::replace` |

### 5.3 正片

| action | 對應 |
|---|---|
| `ReloadBreak` | `src/youtube_play.rs` 的 `Reload::run`，`src/youtube_ads.rs` 的 `MidrollGate::add` |
| `ReloadStart` | `src/youtube_play.rs` 的 `Reload::run`（log 是 `new break before the video: not asked for`） |
| `RecvVideo` | `src/youtube_media.rs` 的 `finish_segment`。廣告期間放進 `ahead` |
| `GiveVideo` | `src/youtube_ads.rs` 的 `GatedTrack::segment` 與 `MidrollGate::pass`，`src/youtube_media.rs` 的 `SabrTrack::segment` |
| `Ask` | `MidrollGate::pass` 把 `Answer::None` 改成 `Answer::Asked`，再呼叫 `MidrollGate::resolve` |
| `AskAhead` | `MidrollGate::ask_ahead`（位置快到了，或已經過了），由 `MidrollGate::watch` 的執行緒呼叫 |
| `Answer`（只有預測） | `src/youtube_play.rs` 的 `AdBreaks::during_video` 回傳 `BreakVerdict::PlayOn`。`Placements::only_without_video` 是真時也是這個答案（決定 243） |
| `Answer`（播廣告） | `during_video` 回傳 `BreakVerdict::Ads`，`Midrolls::take` 與 `Midrolls::build` 準備串流，`MidrollGate::resolve` 記下 `Answer::Ads` |
| `Answer`（停止） | `during_video` 回傳 `BreakVerdict::Stop`，或 `resolve` 找不到接收者，或 `Midrolls::take` 回傳 `false` |
| `BreakStops` | `MidrollGate::pass` 回傳 `MIDROLL_MSG`。第 2 個條件（`StopAtBreak`）是 `MidrollGate::reached` 與 `stops_at`，`Midrolls::due` 給沒有廣告的時段，`Midrolls::resume` 回傳 `Error::Midroll` |
| `BreakAds` | `MidrollGate::reached` 與 `Midrolls::due`，`yt_play.rs` 的 `StageCtx::video_link` 與 `at_break`，`src/ui.rs` 的 `Player::set_stage_over` 與 `Player::pass` |
| `PlayVideo` | `src/engine.rs` 的 `View::tick`。`Player::pass` 不畫位置到了以後的影格 |
| `SeekVideo` | `src/ui.rs` 的 `Player::seek_to`，`GatedTrack::begin` |
| `VideoEnd` | `src/ui.rs` 的 `Player::watch_end` |
| `Leave` | `src/ui.rs` 的 `Player::close`，`src/browse.rs` 的 `end_play` |

- `Opens`、`Answers`、`Asks`、`MidAnswers`、`MidAds` 是分組，不是另外的步驟。
- `Stop`、`End`、`TakeAds`、`SendAsk` 是 action 的共用部分。
- `Done` 是正常結束後的空步驟。

## 6. 反例與故意錯誤的設定

### 6.1 清單沒有列出的片頭廣告（REQ-FML-030，已修正）

Y-ADS-UNLISTED（#871，PR #959，3561ec6a）修正了這個問題。TD-YT-UNLISTED-NOWAIT（#971，PR #987，76bb8ec1）照決定 245 改了做法：不再播這種廣告，改成停止。

要重現修正前的反例時，把 `ads.cfg` 的 `Unlisted` 改成 `"drop"`。TLC 回報 `UnlistedStops` 違反，共 4 個狀態：

| 狀態 | action | 結果 |
|---|---|---|
| 1 | 初始 | |
| 2 | `OpenAds` | 有廣告清單，或清單是空的 |
| 3 | `NextStage` | 第 1 個階段開始 |
| 4 | `UnlistedAd` | 清單外的分段到了。分段丟掉，播放沒有停止 |

main 現在的行為：

- `open` 不送 SABR 請求，也不搜尋清單外的廣告。第 1 個 SABR 請求在 engine 載入軌時才送。
- 收到清單外的影片 id 時，下面 2 種情況會停止，顯示 `ADS_MSG`，log 有 1 行 `unlisted ad: stop`：
  - 在廣告階段，或廣告結束後、下一個階段的軌還沒有載入。片頭與片中都算。使用者已經略過這個時段時不停止。
  - 在正片階段，engine 還沒有拿到正片的分段，而且使用者沒有略過最後播的時段。
- 其他時間只丟掉這個分段，播放繼續。

這和 `Unlisted = "stop"` 一致。

略過後的例外（REQ-FML-030、REQ-YT-081）：

- 使用者按了略過以後，這個時段算已經略過。程式丟掉清單外的分段，接著播正片。
- 片頭與每個片中時段有各自的略過狀態。片頭的略過不算片中的時段，片中的略過也不算下一個片中的時段。
- 正片從片中位置之後開始時，片中廣告在第 1 個正片分段之前播。這時也看最後播的時段有沒有略過。
- 模型用 `Skip` 把 `skipped` 改成 `TRUE`，用 `BreakAds` 改回 `FALSE`。`UnlistedAfterSkip` 檢查略過後分段不改變播放。`DropsOnlyAfterSkip` 檢查沒有略過這個時段時不丟掉分段。
- DEF-YT-SKIP-UNLISTED（#1000）修正前，程式等到正片的軌載入才算略過片頭。略過後、軌載入前收到分段時，播放會停止。
- DEF-YT-SKIP-UNLISTED-MID（#1002）修正前，程式不看片中廣告的略過。略過後收到分段時，播放會停止。

要重現 #1002 修正前的反例時，把 `Skip` 的 `skipped' = TRUE` 改成 `skipped' = (brk = None)`。TLC 回報 `UnlistedAfterSkip` 違反，共 11 個狀態。最後 2 個是片中廣告的 `Skip` 與 `UnlistedAd`。

要重現 #1000 修正前的反例時，把 `ads.cfg` 的 `SkipEndsBreak` 改成 `FALSE`。TLC 回報 `UnlistedAfterSkip` 違反，共 7 個狀態：

| 狀態 | action | 結果 |
|---|---|---|
| 1～3 | 初始、`OpenAds`、`NextStage` | 可以略過的片頭廣告開始 |
| 4～5 | `RecvAd`、`PlayAd` | 播過略過時間 |
| 6 | `Skip` | 使用者按了略過，正片還沒有載入 |
| 7 | `UnlistedAd` | 清單外的分段到了。播放停止 |

Rust 測試（REQ-FML-005）：

- `an_ad_in_no_list_stops_before_the_video`
- `an_ad_in_no_list_stops_the_stage_of_a_listed_ad`
- `an_ad_that_no_list_names_stops_the_load_of_the_video`
- `a_segment_of_another_video_is_dropped_after_the_video_started_or_a_skip`
- `an_unlisted_segment_between_a_skip_and_the_video_is_dropped`
- `a_skip_counts_for_its_own_break_only`
- `a_skip_in_the_first_midroll_ad_leaves_out_the_second`
- `a_skip_after_a_seek_over_2_breaks_counts_for_the_first_only`

### 6.2 廣告失敗後按 `Enter`（REQ-FML-033，已修正）

DEF-YT-AD-FAIL-SKIP（#954，PR #960，ba3a41fd）修正了這個問題。下面是修正前的反例。要重現時，把 `ads.cfg` 的 `NextChecksError` 改成 `FALSE`。

片頭廣告與片中廣告用同一段程式，所以 2 種都有這個問題。TLC 回報 `NoVideoAfterFailure` 違反，共 10 個狀態。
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

修正前的原因：

- `Player::pass` 先呼叫 `skip_pass`，再檢查 `view.error()`。所以錯誤畫面顯示時，`Enter` 仍然能略過。
- 開始下一個階段前，沒有檢查上 1 個 engine 的錯誤。監看執行緒最多 250 ms 後才看到網路錯誤，而且看不到解碼失敗。

main 現在的行為：

- `Player::ad_error` 直接讀 engine 的錯誤與網路錯誤。有錯誤時，`Player::ad_view` 不給略過，`Enter` 與按鈕都沒有作用。`Player::watch_end` 也不結束廣告階段。
- `yt-play`：engine 結束時，`stage_failure` 合併 2 種錯誤，`StageCtx::stage_over` 記下 `ad_failed`。先略過、後看到錯誤時也會記下。`StageCtx::start_next` 看到 `ad_failed` 就停止。
- 選片畫面：`next_stage` 檢查 `Playing::ad_error`。`finish_engine` 之後才看到的錯誤放進 `broken`，`stage_work` 看到它就停止。

這和 `NextChecksError = TRUE` 一致。模型的 `Skip` 在有錯誤時仍可發生，比 main 寬。它代表使用者先略過、engine 結束時才看到錯誤的順序。`NextStage` 擋住這 2 種情況。安全性質的結論對 main 成立。模型不能證明 main 在有錯誤時接受略過。

Rust 測試（REQ-FML-005）是 `an_ad_that_failed_cannot_be_skipped` 與 `no_stage_follows_an_ad_that_failed`。

### 6.3 重新取得的回應加了片中位置（REQ-FML-033 (c)，已修正）

Y-ADS-2B-FOLLOW（#878，PR #975，20b28701）照 lead 決定 242 修正了這個問題。下面是修正前的反例。要重現時，把 `ads.cfg` 的 `StopAtBreak` 改成 `FALSE`，再刪除 `BadBreakStops`。

TLC 回報 `NoPlayPastBadBreak` 違反，共 11 個狀態：

| 狀態 | action | 結果 |
|---|---|---|
| 1～3 | 初始、`OpenAds`、`NextStage` | 正片階段從位置 2 開始，回應沒有片中位置 |
| 4～6 | `RecvVideo`，3 次 | 正片的分段到了 |
| 7 | `GiveVideo` | engine 拿到最後 1 個分段 |
| 8 | `ReloadBreak` | 重新取得的回應有片中位置 1 |
| 9 | `AskAhead` | 詢問 `ad_break` |
| 10 | `Answer` | 有不能播的廣告、不認得的項目，或沒有答案。答案是停止 |
| 11 | `PlayVideo` | 正片在位置 1 之後繼續播 |

不刪除 `BadBreakStops` 時，TLC 在狀態 10 回報它違反：正片過了位置 1，但沒有 action 能停止。`BadBreakStops` 與 `NoPlayPastBadBreak` 都刪除時，其他性質全部通過，共 368863 個不同的狀態。

修正前的原因：

- `MidrollGate::pass` 只在 engine 要下一個分段時回傳錯誤。engine 在重新取得回應前拿到的分段會照常播。
- `MidrollGate::reached` 只檢查 `Answer::Ads`，不檢查 `Answer::Stop`。

main 現在的行為：

- `MidrollGate::reached` 也檢查 `Answer::Stop`。位置到了答案是停止的時段時，正片的 engine 結束，畫面顯示 `MIDROLL_MSG`。
- `MidrollGate::ask_ahead` 也詢問已經過了的位置。所以 engine 不再要分段時，這個時段仍然會詢問。

這和 `StopAtBreak = TRUE` 一致。

Rust 測試（REQ-FML-005）是 `an_added_break_that_stops_ends_the_play_at_its_position` 與 `a_break_added_after_its_fragments_were_given_stops_the_play`。

### 6.4 故意錯誤的設定

這些修改不是現在的程式。它們確認模型會抓到違反：

| 對 `ads.tla` 的修改 | TLC 回報違反的項目 |
|---|---|
| 廣告階段也給正片的分段 | `VideoAfterAds` |
| 第 1 則廣告播完就播正片 | `NoAdLeftOut` |
| 略過不檢查時間 | `SkipAfterItsTime` |
| 略過後播下一則廣告 | `NoAdAfterSkip` |
| 上一個時段的略過也算下一個片中時段 | `DropsOnlyAfterSkip` |
| 片中廣告的略過不算 | `UnlistedAfterSkip` |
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

下面 2 點來自讀程式，不是 TLC 的反例。第 1 點已經修正：

1. 回應有 2 個片頭的位置，而且時間相同時，`prepare` 以前會各問 1 次（REQ-FML-034）。Y-ADS-2B-FOLLOW（#878）照 lead 決定 240 修正：同一個位置只問 1 次。
2. 重新取得的回應加了片中位置，答案是播廣告。`ad_break` 回應較慢時，正片可能先播過這個位置。廣告會晚一點播，但不會少播。超過 1 s 時，正片從停住的位置接著播。lead 決定 242 第 4 點維持現狀。模型允許這個順序，性質都通過。

正片階段重新取得的回應第 1 次出現片頭的位置時，程式不詢問。lead 決定 240 第 3 點 (c) 維持現狀，因為片頭廣告的時間已過。模型用 `ReloadStart` 與 `NoLateStartAsk` 檢查它（REQ-FML-034 (d)）。

## 7. 公平性假設

| 假設 | 意思 |
|---|---|
| `WF_vars(Opens)`、`WF_vars(Answers)`、`WF_vars(MidAnswers)` | `player` 與 `ad_break` 的請求最後會有結果，失敗也算 |
| `WF_vars(RecvAd)`、`WF_vars(RecvVideo)` | 服務最後會送達分段（REQ-FML-035） |
| `WF_vars(NextStage)`、`WF_vars(PlayAd)`、`WF_vars(AdEnd)`、`WF_vars(PlayVideo)`、`WF_vars(VideoEnd)` | 播放器會繼續播，播完後會開始下一個階段 |
| `WF_vars(AdWatch)`、`WF_vars(AdStopped)` | 監看執行緒最後會看到網路錯誤，並停止播放 |
| `WF_vars(GiveVideo)`、`WF_vars(Asks)` | engine 會繼續要正片的分段，片中位置最後會詢問 |
| `WF_vars(BreakStops)`、`WF_vars(MidAds)` | 到了片中位置時，播放器最後會停止，或開始播廣告 |

- 使用者的按鍵、失敗、清單外的分段、重新取得回應沒有公平性假設。它們可能發生，也可能不發生。
- `VideoStarts` 的意思：正片最後會開始（片中廣告後會再開始），或廣告失敗，或播放已經結束。
- 模型沒有暫停。使用者暫停廣告後不再繼續時，正片不會開始。
