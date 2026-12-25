# qa 報告：Y-JSC-ISOLATE

- **Issue：** #750（PR #753）
- **合併 commit：** `9733aec1`
- **執行檔：** main `9733aec1`，用 `git archive` 取出後在本機 release build（帳號實測，決定 191）。`omniplay` 與 `omniplay-ytbg`（`--features ytbg`）放在同一個目錄。
- **日期：** 2026-12-25
- **判定：** 驗收條件 6 PASS。條件 1～5、7 依 CI 與 review。

## 方式

- 指令：`yt-play ES_jsbC0JRc 60`，用主 tree 的 `tools/headless.sh`。執行 1 次。
- 帳號：使用者的免費帳號（cookie 25 個）。
- log 在寫檔前過濾（查詢字串、cookie 與 token 的值、40 字元以上的字串）。
- 比較的對象：`docs/qa/YT-FIRST.md` 的 60 秒播放（PR #724 `936cb3d8`）。

## 結果

| 項目 | YT-FIRST | 本次（`9733aec1`） | 判定 |
|---|---|---|---|
| 結束碼 | 0 | 0 | 相同 |
| 輔助程序 | `po_tokens n=1 lens=[128]`，`helper ended after 8362 ms` | `po_tokens n=1 lens=[128]`，`helper ended after 3293 ms` | 相同 |
| `base.js` | 播放器 `4c4e7363` | `base.js player=4c4e7363 cached len=3213302` | 相同 |
| 格式 | video itag 137（1080，`avc1.640028`），audio itag 140（`mp4a.40.2`） | 相同 | 相同 |
| 不加密路徑 | `[video] service=youtube path=clear scheme=clear segment=1 1920x1080` | 相同 | 相同 |
| 第 1 個畫格（從執行指令算起） | 12.05 秒 | 4.67 秒 | 記錄 |
| 畫格 | `shown=1797 dropped=3 (0.17%) span=60.51s avg_fps=29.68` | `shown=1779 dropped=0 (0.00%) span=59.81s avg_fps=29.73` | 相同 |
| 影音同步 | `p95|err|=3.1ms max|err|=30.3ms` | `n=1749 mean=-0.6ms p95|err|=0.8ms max|err|=14.1ms; startup max|err|=1.4ms; checkpoints=11 max|err|=1.6ms` | 相同 |
| `n` 的錯誤 | 沒有 | 沒有 `youtube_jsc:` 的錯誤行，沒有 `服務協定改變` | 相同 |
| 播放統計 | `playback` 1 次，`watchtime` 2 次 | `playback` 1 次，`watchtime` 3 次 | 記錄 |
| log 不含值 | cookie 只有名稱 | cookie 只有名稱。沒有 cookie 值、token、`visitorData`。過濾規則 0 次命中 | PASS |

- 播放結束後，`pgrep` 找不到這個執行檔的程序。
- 本次的時間比 YT-FIRST 短。輔助程序與 `base.js` 快取的狀態不同，qa 不判斷原因。

## 其他

- log 沒有求解子行程的啟動或結束的行，所以 qa 只從結果判斷子行程正常。
- 播放會送統計，影片會進帳號的觀看紀錄。
