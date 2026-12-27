# DEF-ATV-RESUME-LEAD：Apple TV 從「繼續觀看」開始時，早開始 1 段片頭的長度

來源：lead `wt/lead-build/lead-atv-resume-cursor.md`。PR #1180（APPLETV-PROGRESS，issue #1179）作者列的既有問題。

程式以 main 4daaca6e 與 PR #1180 head 05f56e86 為準。只讀程式與 qa 紀錄。沒有用帳號，沒有播放。

## 1. 結論

- 屬實。「繼續觀看」的位置是正片的位置。omniplay 直接把它當播放器的位置 seek，所以早開始「正片之前各段的合計」。
- 早開始的量依片子而定。禁谷與失敗會傳染約 8 s（片頭 8.008 s）。OBS2 的集與 OBS3 的集約 50 s。
- 開始後立刻停止時，回報的正片位置會往前退這段長度（PR #1180 的 `Timing::position`）。
- 修正：開始位置加上正片之前的長度。這個長度用 PR #1180 的 `Timing` 算，不另外找欄位。
- 不屬於高風險 8 項。要改的 `src/appletv_play.rs` 與 `src/browse.rs` 和 #1180 相同，等 #1180 合併後開工。

## 2. 證據

### 2.1 位置是正片的位置

| 紀錄 | 播放器的位置 | 正片的位置 | 差 | 正片之前的合計 |
|---|---|---|---|---|
| `docs/qa/APPLETV-PROGRESS-OBS2.md` 第 46 行（第 2 集） | `playCursorInSeconds=58` | `contentPlayCursorInSeconds=8` | 50 s | 第 1、2 段 50.05 s |
| `docs/qa/APPLETV-PROGRESS-OBS3.md` 第 46、47 行（第 4 集） | 28 | 0（還在片頭內） | — | 第 1、2 段 50.3 s |
| `docs/qa/APPLETV-PROGRESS-OBS.md` 第 76 行（失敗會傳染） | 停在 333.9 s | 326 | 7.9 s | 片頭 8.0 s（第 3 節） |

- OBS2 第 1.2 節：網頁版送的 `mainContentInfo.playHeadInMilliseconds` 是播放器位置減 50000。「繼續觀看」的值等於它（第 50 行）。
- 所以「繼續觀看」的 `contentPlayCursorInSeconds` 是正片的位置，不是播放器在媒體裡的位置。

### 2.2 omniplay 把它當播放器的位置

1. `up_next_title` 讀 `playable.playEvent.contentPlayCursorInSeconds`，放進 `bookmark_s`（`src/appletv_catalog.rs:542`）。
2. `movie_start_s` 用 `appletv_catalog::start_s(bookmark, runtime)`（`src/browse.rs:2533`）。`start_s` 只處理接近結尾的情形，不換算（`src/appletv_catalog.rs:563`）。
3. engine 開始後 `view.seek(start_s)`（`src/browse.rs:6024`、`src/browse.rs:6066`）。engine 的時間是媒體的時間，對齊 `EXTINF`（DEF-ATV-LEAD-SHIFT）。
4. 實測的 log 相符：`docs/qa/DEF-ATV-LEAD-SHIFT.md` 第 2.2 節，失敗會傳染 `start_s=326 (bookmark)`，`seek first frame pts=326.034s`。播放器從 326 s 開始，是正片的 318 s，早了約 8 s。

### 2.3 PR #1180 已經知道正片從哪裡開始

PR #1180 的 `src/appletv_progress.rs` 有 `Timing`：

- 有 `EXT-X-SESSION-DATA` 時：`Content::Session { starts, .. }`，`starts` 是 pre-roll 各段的合計（`session_content`）。
- 沒有時：`Content::Playlist { lead, .. }`，`lead` 是最長 1 段之前各段的合計，單位 ms（`playlist_content`）。
- 停止時用它把播放器位置換成正片位置（`Timing::position`）。開始時沒有用它做反方向的換算。

## 3. 查過又排除的原因

| 原因 | 判斷 | 依據 |
|---|---|---|
| engine 的 seek 不準 | 排除 | `first pts=326.034s`，目標 326 s，相差 34 ms |
| DEF-ATV-LEAD-SHIFT 前的時間軸往回跳 | 排除 | 那個缺陷只影響從頭播。seek 到 region 1 時時間軸已對齊 `EXTINF`（`docs/triage/DEF-ATV-LEAD-SHIFT.md` 第 2.3 節） |
| 改用 `playCursorInSeconds` 就好 | 不採用 | 「繼續觀看」的回應有沒有這個欄位，紀錄沒有寫（`docs/qa/APPLETV-OBS4.md` 第 153 行只列出 content 的欄位）[待觀察]。用 `Timing` 換算不需要新的欄位，也和回報用同 1 個換算 |

OBS 的第 1 次停止（停在 193.8 s，正片 151）差 42.8 s，和 8 s 對不上。原因沒有找到。第 2 次（7.9 s）和片頭的長度相符。這不影響本缺陷的結論。

## 4. 修正交接單

### Scope

- `src/appletv_progress.rs`：`Timing` 加 1 個函式，回傳正片之前的長度（秒）。
- `src/appletv_play.rs`：`Opened` 加 1 個欄位 `content_start_s: Option<f64>`，值來自 `Timing`。
- `src/browse.rs`：Apple TV 的開始位置來自 bookmark 時，seek 到 `start_s + content_start_s`。
- 各自的測試。

前提：PR #1180 合併後開工，從合併後的 main 開分支。

### Steps

1. `Timing` 加 `content_start_s()`：
   - `Content::Session`：`starts`。
   - `Content::Playlist`：`lead / 1000`（秒，保留小數）。
2. `appletv_play::Opened` 加 `content_start_s`。`Timing` 是 `None` 時也是 `None`。
3. `src/browse.rs` 的 Apple TV 開始流程：
   - `start_s > 0` 而且來源是 bookmark 時，seek 到 `start_s + content_start_s`。
   - `content_start_s` 是 `None` 時，照舊 seek 到 `start_s`，log 寫 `content_start=unknown`。
   - log：`play start position id=<id> start_s=<正片秒數> player_s=<播放器秒數> (bookmark)`。
4. 不改這 3 處：
   - `appletv_catalog::start_s` 的結尾判斷。它用 `contentMediaLengthInSeconds` 和正片位置比，2 者都是正片的時間。
   - 授權過期後的重開（`reopen_start_s`）。它用的是播放器的位置，不用換算。
   - 其他服務。只改 Apple TV。

### Acceptance Criteria

1. 單元測試：
   - `Content::Session { starts: 50.0, .. }`：`content_start_s()` 是 `Some(50.0)`。
   - `Content::Playlist { lead: 50_008, .. }`：`Some(50.008)`。
   - bookmark 326，`content_start_s` 是 8.008：seek 到 334.008。
   - bookmark 326，`content_start_s` 是 `None`：seek 到 326，log 有 `content_start=unknown`。
   - 開始後立刻停止（播放器在 334 s）：`Timing::position` 的正片位置是 326 s，不往前退。
2. 合併後的實測（qa，要 Apple TV 租約）：
   - 從「繼續觀看」開始 1 部有 bookmark 的片，播 20 s 後停止。
   - log 的 `player_s` 等於 `start_s` 加片頭的長度。
   - 停止後的「繼續觀看」位置，比開始時多約 20 s，不少於開始時。

### 一行試播

`cargo test --lib appletv_progress::tests::content_start`（帳號實測只由 qa 在合併後做）。

## 5. 要 triage 查的項目

1. OBS 第 1 次停止的差 42.8 s 為什麼和片頭的 8 s 不同。下次 qa 有 Apple TV 租約時，記下停止時的播放器位置與 `np/play/json` 的 2 個位置。
