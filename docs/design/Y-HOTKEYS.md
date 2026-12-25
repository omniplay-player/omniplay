# Y-HOTKEYS：播放快捷鍵對齊 YouTube 網頁版

需求：REQ-PLAY-072～076、078（`docs/requirements/player.md`）。issue #891。

本文件定播放畫面新增的按鍵、速度提示、逐格的做法與廣告期間的限制。3 個服務共用 1 份按鍵表：`src/player_keys.rs` 的 `KEYS`。

## 1. 按鍵

| 按鍵 | 動作 | 服務 |
|---|---|---|
| `J`、`L` | 往後、往前跳 10 秒，和左、右方向鍵相同 | 全部 |
| `0`～`9` | 跳到片長的 0%～90% | 全部 |
| `Home`、`End` | 跳到開頭、結尾 | 全部 |
| `,`、`.` | 暫停時往前、往後 1 格 | 全部 |
| `<`、`>` | 播放速度減、加 1 級 | 全部 |
| `Shift`＋`N`、`Shift`＋`P` | 下一部、上一部 | YouTube |

- `End` 跳到片尾前 0.5 秒（REQ-PLAY-022），再播完。暫停時停在這個位置。
- 只按 `N` 時，照舊播放下一集。`Shift`＋`N` 不換集。

各狀態的規則：

| 狀態 | 規則 |
|---|---|
| 音軌與字幕面板、播放速度選單、畫質選單、選集面板開著 | 跳轉、逐格、換影片不作用 |
| 播放速度選單開著 | `<`、`>` 改速度，反白跟著移動 |
| 其他選單開著 | `<`、`>` 不作用 |
| 文字輸入框有焦點 | 只有 `Esc` 操作播放器 |
| 廣告期間 | 跳轉、逐格、速度（含速度按鈕）、換影片不作用。暫停、音量、全螢幕、結束播放照常。log 印 `key blocked via=<按鍵> reason=ad` |

## 2. 控制列的按鍵說明

滑鼠停在按鈕上時，出現名稱與按鍵。版面照 `docs/design/UX-STYLE-PLAYER.md`，只改文字。

| 按鈕 | 文字 |
|---|---|
| 播放、暫停 | 「播放（空白鍵、K）」、「暫停（空白鍵、K）」 |
| 倒退 10 秒 | 「倒退 10 秒（←、J）」 |
| 快轉 10 秒 | 「快轉 10 秒（→、L）」 |
| 播放速度 | 「播放速度（S、<、>）」 |

## 3. 速度提示

改速度時，畫面中央顯示倍數，例如「1.25 倍」。快捷鍵與選單都會顯示。

| 項目 | 值 |
|---|---|
| 位置 | 影片區的正中央 |
| 字級 | 28，白色 |
| 底框 | 黑色，不透明度 200／255，圓角 6 |
| 內距 | 左右 20，上下 12 |
| 時間 | 1 秒。沒有淡入淡出。再改速度時重新計時 |

到最小或最大時再按，速度不變，提示仍然顯示。使用者因此知道已經到底。

![速度提示](Y-HOTKEYS/speed.png)

速度清單：

- Netflix、Disney+、測試內容：0.5、0.75、1、1.25、1.5 倍。
- YouTube（`browse` 與 `yt-play`）：0.25～2 倍，每級 0.25，共 8 級。
- `atempo` 濾鏡最慢是 0.5 倍。0.25 倍用 2 個濾鏡串接。

連續按 `<`、`>` 時，程式丟掉還沒送出的舊速度聲音，直接用最新的速度重做。

## 4. 逐格

- 往後 1 格：顯示解碼佇列的下一格。不重新下載。
- 往前 1 格：從這一格前 250 毫秒重新解碼，取這一格之前的最後 1 格。找不到時，範圍放大 4 倍再找，直到片頭。
- 重新解碼走原本的路徑。加密的內容走 CDM 的 `DecryptAndDecodeFrame`。
- 往前 1 格只用主檔，不用低解析度檔。
- 逐格後保持暫停。播放位置是顯示的那一格。按播放時，程式跳到這一格再開始。
- 不能逐格時，畫面與位置不變。log 印 `frame step unavailable reason=<原因>`。

| 原因 | 意思 |
|---|---|
| `start`、`end` | 已經是第 1 格或最後 1 格 |
| `loading` | 還沒有畫面，或跳轉還沒完成 |
| `busy` | 前 1 次逐格還沒完成 |
| `network`、`stopped` | 網路中斷，或播放已停止 |
| `unsupported` | 平台播放器不支援（Windows 的 Media Engine） |

## 5. 下一部與上一部（YouTube）

| 開始播放的地方 | `Shift`＋`N` | `Shift`＋`P` |
|---|---|---|
| 播放清單 | 清單的下一部。最後 1 部不做事 | 清單的上一部。第 1 部不做事 |
| 其他頁 | 推薦清單的第 1 部 | 不做事 |

- 播放頁的資料還沒讀到時，不做事。log 印 `youtube next-video none` 或 `youtube prev-video none`。
- 沒有終點的合輯（`isInfinite`）不做事，和 REQ-YT-092 相同。
- 視窗保持目前的全螢幕狀態。
- `yt-play` 沒有播放頁，所以 `Shift`＋`N`、`Shift`＋`P` 不做事。

## 6. 選片畫面（REQ-PLAY-078）

YouTube 頁原本就有方向鍵、`Enter`、`Esc`、`/`。只補 1 個差異：焦點在頂端列時，`/` 也開啟搜尋，和 Netflix 的首頁相同。

## 7. 沒有做的項目（REQ-PLAY-077，選做）

- `+`、`-` 調字幕大小：沒有做。
- `?` 快捷鍵說明：沒有做。之後要做時用這個版面：影片區中央的面板，樣式照音軌與字幕面板，2 欄（按鍵、動作），內容由 `KEYS` 產生。再按 `?` 或 `Esc` 關閉。

## 8. 要改的檔

| 檔案 | 改動 |
|---|---|
| `src/player_keys.rs`（新） | 按鍵表、按鍵的動作、速度提示 |
| `src/ui.rs` | 按鍵處理移到 `player_keys.rs`。速度清單。測試腳本的 `shift+` |
| `src/player_menu.rs`、`src/player_bar.rs`、`src/player_next.rs` | 速度清單、按鍵說明、`Shift`＋`N` 不換集 |
| `src/engine.rs`、`src/media.rs` | 逐格。連續改速度 |
| `src/atempo.rs` | YouTube 的 8 級、0.25 倍 |
| `src/browse.rs`、`src/browse_youtube.rs`、`src/browse_youtube_watch.rs`、`src/youtube_catalog.rs` | 下一部、上一部。頂端列的 `/` |
| `src/theme.rs` | 速度提示的字級與內距 |
| `src/bin/omniplay/commands/play.rs`、`yt_play.rs` | 各服務的速度清單 |
| `docs/usage.md` | 第 3.3 節、第 6.1 節 |

## 9. 測試

- `ui::tests::hotkeys_*`：REQ-PLAY-072～076。
- `engine::tests::frame_step_*`：往前、往後、兩端、網路中斷、繼續播放的位置。
- `atempo::tests`：0.25、2 倍的音高與長度。
- `player_keys::tests::usage_lists_the_same_keys`：`docs/usage.md` 的表和按鍵表相同。
- `browse_youtube::tests::video_step_in_and_outside_a_playlist`、`browse_keys_open_the_second_card_and_come_back`：REQ-PLAY-075、078。

畫面與播放（debug 版，`tools/headless.sh`，公開測試內容）：

- `test-play`：每按 1 次 `.` 或 `,`，pts 差 41.7 毫秒。往前 1 格從按鍵到顯示用 0.9～1.4 秒，往後 1 格用 0.02 秒。往前要重新解碼，所以比較慢。
- `browse --fake`：播放清單的第 1 部按 `Shift`＋`N` 播第 2 部，再按 `Shift`＋`P` 回到第 1 部。首頁的影片按 `Shift`＋`N` 播推薦的第 1 部，全螢幕不變。
- 單元測試不讀寫使用者的 `settings.json`（`Player::restore_volume`、`save_volume`）。
