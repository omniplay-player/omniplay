# UX-WIN-CDM-ERROR：Windows 版 browse 播 CDM 內容失敗的錯誤畫面

需求：REQ-XPL-030 (7a)～(7e)（`docs/requirements/platforms.md`）。issue #457。

## 1. 範圍

- Windows 版沒有 Widevine CDM 的播放路徑。
- `browse` 播放要 CDM 的內容時，播放失敗，程式不結束。
- 其他指令照舊：stderr 印 1 行錯誤，結束碼 1。
- Linux 版的行為不變。

## 2. 用哪一個錯誤畫面

用播放畫面的錯誤畫面（REQ-PLAY-083）。這是播放器在第 1 格之前停在錯誤時的畫面。REQ-UX-070 的載入畫面在這時以 `loading hide reason=error` 結束，換成錯誤畫面。

理由：

- (7b) 要求第 1 次 `Esc` 回到詳細頁，第 2 次 `Esc` 回到選片畫面。播放畫面的 `Esc` 有這個行為（REQ-BRW-024）。
- (7c) 要求直接播放的 `Esc` 回到選片畫面。播放畫面的 `Esc` 也有這個行為。
- 開始階段的錯誤只在詳細頁下方顯示「無法播放：」訊息。這時畫面已經是詳細頁，第 1 次 `Esc` 會到選片畫面，不符合 (7b)。

## 3. 畫面

版面沿用現在的播放錯誤畫面（`ui::draw_message`），只換文字。

| 項目 | 值 |
|---|---|
| 底色 | 播放畫面的底色（黑），沒有影片 |
| 文字位置 | 畫面中央，和其他播放錯誤相同 |
| 文字 | `此平台不能播放這個內容：Windows 版沒有 Widevine CDM 的播放路徑。按 Esc 返回。` |
| 文字常數 | `platform::windows::NO_CDM_SCREEN` |
| 控制列與「返回」鈕 | 不顯示（和其他播放錯誤相同） |
| 重試鈕 | 不顯示。重試鈕只用在 E123 |

文字不用服務名稱、商標與品牌配色。

## 4. 按鍵

| 按鍵 | 結果 |
|---|---|
| `Esc` | 回到開始播放前的畫面（REQ-BRW-024）。從詳細頁開始時，回到詳細頁。直接播放時，回到選片畫面，焦點與捲動位置不變 |
| `Q` | 和 `Esc` 相同，離開播放畫面。全螢幕時的 `Esc` 先回到視窗模式（REQ-PLAY-041） |
| 在選片畫面按 `Q` | 照常結束程式，結束碼 0 |

播放失敗後可以繼續選片。連續失敗多次，程序也不結束。

## 5. stderr

browse 播放失敗時，engine 印 1 行：

```
[engine] 此平台不能播放這個內容：Windows 版沒有 Widevine CDM 的播放路徑。按 Esc 返回。
```

其他指令（`test-play`、`test-hls`、`test-seek`、`test-audio`、`test-video`）照舊印下面這行，結束碼 1：

```
error: 此平台沒有 Widevine CDM 的播放路徑，不能播放這個內容（REQ-XPL-030）
```

## 6. 程式

| 檔案 | 修改 |
|---|---|
| `src/platform/windows.rs` | 新增錯誤型別 `NoCdm`、`is_no_cdm`、畫面文字 `NO_CDM_SCREEN`。`no_cdm()` 只給 browse 以外的指令用 |
| `src/cdm.rs` | Windows 的 `Cdm::load` 回傳 `NoCdm`，不結束程式。新增 `load_failed`（engine 的錯誤文字）、`load_or_exit`、`check_or_exit` |
| `src/engine.rs` | CDM 載入失敗的文字改用 `cdm::load_failed`（lead 同意的 1 行） |
| `commands/test_play.rs`、`test_hls.rs`、`test_seek.rs` | 開始 engine 前呼叫 `cdm::check_or_exit`，保留結束碼 1 |
| `commands/test_audio.rs`、`test_video.rs` | 改用 `cdm::load_or_exit`，保留結束碼 1 |

Linux 版：`cdm::AVAILABLE` 是 true，`load_failed` 的文字和以前相同。

## 7. 實機驗收（peer 在 home 執行）

1. 在 Windows 電腦的 PowerShell 執行：`omniplay.exe browse --fake tests\fixtures\browse 2> browse-err.txt`。
2. 開啟 1 部片的詳細頁，按「播放」。確認錯誤畫面出現，畫面有第 3 節的文字。
3. 等 10 秒。確認視窗仍在。
4. 按 `Esc`。確認回到同一部片的詳細頁。再按 `Esc`。確認回到選片畫面。
5. 從主打區的「播放」或展開卡片的播放鍵播放。確認出現錯誤畫面。按 `Esc`，確認回到選片畫面。
6. 再播放 3 次。確認程序仍在，畫面可以操作。
7. 在選片畫面按 `Q`。執行 `$LASTEXITCODE`，確認是 0。
8. 開啟 `browse-err.txt`。確認每次播放有 1 行第 5 節的 `[engine]` 錯誤。
