# qa：Y-HOTKEYS（#891，PR #896）

- 日期：2026-12-27
- 版本：main 60cf1780 的 release build。這個 commit 包含合併 commit 6d83fac3。
- 範圍：YouTube 與公開測試內容（Sintel）的部分。
- Netflix 的逐格要租約。pm 這次的交辦不用租約，所以沒有做。

## 1. 決定 222 播放檢查

結果見 `docs/qa/v0.25.0.md` 第 1 節。已登入與未登入的結束碼都是 0，畫格 1153 與 1157。判定：通過。

## 2. YouTube 暫停時逐格

- 指令：`tools/headless.sh` 跑 `yt-play aqz-KE-bpKQ 30`，用真的帳號，設 `NFVIEW_UI_LAYOUT=1`。用 `NFVIEW_UI_SCRIPT` 送按鍵。
- 本機負載：同時段 `uptime` 的 1 分鐘值是 13.80。所以時間只供參考。

| 播放器的 t | 按鍵 | log | 按鍵到 log |
|---|---|---|---|
| 8.008 | 空白鍵 | `pause via=space pos=7.342s` | 0 ms |
| 9.000 | `.` | `frame step dir=next pts=7350.0` | 8 ms |
| 10.000 | `.` | `frame step dir=next pts=7366.7` | 9 ms |
| 11.000 | `.` | `frame step dir=next pts=7383.3` | 9 ms |
| 12.000 | `,` | `frame step dir=prev pts=7366.7` | 493 ms |
| 13.000 | `,` | `frame step dir=prev pts=7350.0` | 393 ms |
| 14.000 | `,` | `frame step dir=prev pts=7333.3` | 396 ms |
| 16.000 | 空白鍵 | `resume after a frame step at 7.333s`，`play via=space pos=7.333s` | 0 ms |

- 往後 1 格時，engine 先跳轉到前面的位置再解碼（`seek to 7.133s`、`7.117s`、`7.100s`）。所以往後比往前慢。
- 每格的間隔是 16.7 ms，和 60 fps 的影片相符。
- 按播放後：`seek first frame pts=7.333s (target 7.333s) after 427 ms`。從逐格停的那一格接著播。
- 影音同步：`sync (pts - clock, after 1 s): n=1124 mean=-7.1ms p95|err|=8.4ms max|err|=13.2ms`。
- 畫格：shown=1244，dropped=7（0.56%）。結束碼 0。
- 判定：通過。

## 3. 速度提示的截圖（驗收 7）

- 指令：`tools/headless.sh` 跑 `test-play 14`（Sintel），`XDG_DATA_HOME` 用暫時的目錄。用 `NFVIEW_UI_SCRIPT` 按 `>` 1 次、`<` 2 次，各截 1 張 omniplay 自己的視窗。
- log：
  - `speed pick 1.25 via=>`
  - `speed pick 1 via=<`
  - `speed pick 0.75 via=<`
- 截圖（1280×720）：
  - 第 1 張：畫面中央有「1.25 倍」的提示。
  - 第 2 張：畫面中央有「0.75 倍」的提示。
  - 控制列在 2 張上都正常顯示。
- 截圖只放在暫存目錄，看完已刪除。
- 畫格：shown=305，dropped=1。`decode_errors=0`。結束碼 0。
- 判定：通過。

## 4. `docs/usage.md` 的按鍵表（驗收 6）

- 表上的按鍵和程式一致。
- 文字有 1 處容易看錯：
  - `J`、`L` 那列寫「往後或往前跳 10 秒」，`J` 是往後。
  - `,`、`.` 那列寫「暫停時往前、往後 1 格」。照同一個寫法，`,` 是往前。
  - 程式的 `,` 是 `dir=prev`（往後 1 格），`.` 是 `dir=next`。
- 建議把這列改成「暫停時往後、往前 1 格」，或寫成「上一格、下一格」。這點不影響功能。

## 5. 沒有做的項目

- Netflix 暫停時往前、往後逐格各 3 次，按播放後確認影音同步與 `license released`。這項要 Netflix 的租約。
- 驗收 1～5 的單元測試以 PR #896 的 CI 為準。

## 結論

- YouTube 的部分通過：逐格、從逐格的位置接著播、速度提示、決定 222。
- Netflix 的逐格要租約，這次沒有做。
- `docs/usage.md` 的逐格列寫法容易看錯，建議修改。

## 記錄規則

- log 寫檔前已過濾。只記影片 id、位置、數字。
- 沒有記 cookie、token、`visitorData` 與 URL 參數值。YouTube 沒有截圖。
