# 需要使用者的事（lead 整理，給 coordinator）

更新：2026-12-14。完成一項就在該列寫結果。

## A. 人工確認（v0.1.0 驗收，擋 Done 判定）

由使用者本人在主 tree 執行播放指令（`test-play`，加 `--subs tests/fixtures/subs/zh-Hant.vtt`）。視窗會開在使用者桌面，所以只由使用者本人執行，agent 不執行。也可以等 rc 出來後用 `~/.local/bin/nfview-rc`。

2026-12-14 使用者同意 A 項：rc.1 出來後由使用者本人用 `~/.local/bin/nfview-rc` 一次確認。coordinator 在 rc.1 出來時給使用者試播指令，結果由 coordinator 寫回下表。

lead 補充（2026-12-14）：`v0.1.0-rc.1` 已在 08:38 出了。`~/.local/bin/nfview-rc` 指向 `~/.local/opt/nfplay/v0.1.0-rc.1/nfview`，現在就可以確認。試播參數：`test-play 120 --subs ~/Projects/netflix-linux-poc/netflix-linux-poc/tests/fixtures/subs/zh-Hant.vtt`。

| 任務 | 要確認的事 | 結果 |
|---|---|---|
| G2-AUDIO | 聽得到聲音 | PASS（使用者 2026-12-14 用 nfview-rc v0.1.0-rc.1 確認：「有了 同步」）|
| G3-SYNC | 嘴型與聲音對得上（注意 AAC priming 可能造成約 20～40 ms 的固定偏移） | PASS（使用者 2026-12-14 用 nfview-rc v0.1.0-rc.1 確認：「有了 同步」）|
| G5 | 音量 0% 沒有聲音、100% 最大聲；按 `M` 靜音再按一次恢復 | PASS（使用者 2026-12-14 用 nfview-rc v0.1.0-rc.1 確認：「c/d 正常」）|
| G3-VIDEO | 人物膚色正常（片頭 60 秒後才有人物特寫） | PASS（使用者 2026-12-14 用 nfview-rc v0.1.0-rc.1 確認：「c/d 正常」）|

## B. G7（接 Netflix，v0.2.0）需要的帳號操作

| 項目 | 說明 | 結果 |
|---|---|---|
| 1. Netflix cookie | `~/.config/nfplay/cookies.json` 已存在（lead 只看了檔名，沒有讀內容），但可能過期。G7 開工前，請使用者在 herdr pane 執行 `nfplay login`，重新貼上 `NetflixId`、`SecureNetflixId`（輸入不顯示）。 | 2026-12-14 08:40 lead 用 `nfplay probe` 確認登入有效，暫不需要重新登入。之後由 lead 依 `handoff/NETFLIX-SESSION.md` 管理。 |
| 2. 測試用的 title id | 一集影集（有中文字幕、1080p）與一部電影，各給一個 id 或網址。G7 的驗收、Q-VTT-TSMAP（字幕時間偏移）、REQ-PLAY-101（Netflix 效能）都用同一集。 | 暫用 POC 用過的 81205851、83132062。使用者要指定別的片時再改。 |
| 3. 同意 qa 播放 Netflix | qa 每次只播一部，播完確認 license 已釋放。失敗時可能暫時占住 1 個播放名額（E123）。 | 2026-12-14 使用者同意（經 coordinator）。依 `handoff/NETFLIX-SESSION.md` 的租約規則執行。 |

G7 預計在 G6-SEEK 合併後派工。B 項在那之前準備好即可。

## D. 目錄 API 的確認（B1～B4，v0.3.0）

| 項目 | 說明 | 結果 |
|---|---|---|
| Q1：網頁版首頁是否仍用 `pathEvaluator` | 使用者在自己的 Chrome 開 Netflix 首頁，按 F12 開 DevTools，切到「Network」分頁，篩選欄輸入 `pathEvaluator`，重新整理頁面。回報：有沒有出現 `pathEvaluator` 請求；沒有時，記下首頁資料改用的請求路徑（只記路徑，不要貼 cookie、header 或回應內容）。B1 照 B0 的設計先做，不等這項。 | |
