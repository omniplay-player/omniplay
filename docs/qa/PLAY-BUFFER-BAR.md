# qa 報告：PLAY-BUFFER-BAR

- **Issue：** #323（PR #324）
- **合併 commit：** `7d5a769b`。執行檔：用 `git archive` 取出後 build，大小 31011632 bytes，和 platform 的報告相同。
- **日期：** 2026-12-17
- **方式：** REQ-STY-008 驗收 (4) 的已緩衝部分（lead 在 #323 的留言）。用主 tree 的 `tools/headless.sh`，暫時的 `HOME` 與 3 個 XDG 變數，`OMNIPLAY_NO_AUDIO=1`，`NFVIEW_UI_LAYOUT=1`。只播 Sintel，不送服務的請求。
  - 指令：`test-play 30`。寬版 `OMNIPLAY_WINDOW_SIZE=1888x951`，窄版 `1248x591`，各 1 次。
  - 腳本：第 5 秒暫停，移動滑鼠，第 8 秒截圖。第 9 秒播放，第 10 秒跳到 300 秒。第 14 秒暫停，移動滑鼠，第 15.5 秒截圖。
  - 用 ImageMagick 讀進度列中線（寬版 y=853，窄版 y=512）的像素。截圖只在 qa scratchpad，判讀後刪除。
  - 預期結束點 = 已緩衝秒數 / 888 × 軌寬 + 軌左邊。Sintel 長 888 秒。

## 結果：PASS

| 版面 | 時間點 | log | 進度列中線的像素 | 預期的結束點 |
|---|---|---|---|---|
| 寬版 | 暫停（`pos=3.275s`） | `buffered=16.000` | 已播放 `FFFFFF` x 20–33，已緩衝 `D3D3D3` x 35–50，軌的底 `808080` x 52–1810 | 52.3 |
| 寬版 | 跳轉後暫停（`pos=303.667s`） | `buffered=316.000` | 已播放 x 21–639，已緩衝 `D3D3D3` x 641–656，軌的底 x 658–1810 | 657.7 |
| 窄版 | 暫停（`pos=3.467s`） | `buffered=16.000` | 已播放 x 15–25，已緩衝 `D3D3D3` x 27–35，軌的底 x 38–1185 | 37.1 |
| 窄版 | 跳轉後暫停（`pos=303.642s`） | `buffered=312.000` | 已播放 x 17–421，已緩衝 `D3D3D3` x 423–425，軌的底 x 428–1185 | 427.4 |

- `D3D3D3` 是 rgb(211, 211, 211)。它在已播放（白色，包含拖拉點）的右邊。
- log 的順序，2 種版面相同：開始時 `buffered=none`，接著是 4、8、12、16。`seek to 300.000s (... generation 1)` 後先是 `buffered=none`，再依序是 304、308、312（寬版到 316）。跳轉後沒有出現舊的位置。
- 2 次執行的結束碼都是 0，`panic` 0 行。
- `docs/qa/UX-STYLE-PLAYER.md` 中沒有驗證的已緩衝顏色，改成引用本報告。

## 原始資料

- qa scratchpad 的 `buf/run.sh` 與各次的 log（本機，沒有 commit）。
