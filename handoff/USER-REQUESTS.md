# 需要使用者的事（lead 整理，給 coordinator）

更新：2026-12-14。完成一項就在該列寫結果。

## A. 人工確認（v0.1.0 驗收，擋 Done 判定）

由使用者本人在主 tree 執行播放指令（`test-play`，加 `--subs tests/fixtures/subs/zh-Hant.vtt`）。視窗會開在使用者桌面，所以只由使用者本人執行，agent 不執行。也可以等 rc 出來後用 `~/.local/bin/nfview-rc`。

| 任務 | 要確認的事 | 結果 |
|---|---|---|
| G2-AUDIO | 聽得到聲音 | |
| G3-SYNC | 嘴型與聲音對得上（注意 AAC priming 可能造成約 20～40 ms 的固定偏移） | |
| G5 | 音量 0% 沒有聲音、100% 最大聲；按 `M` 靜音再按一次恢復 | |
| G3-VIDEO | 人物膚色正常（片頭 60 秒後才有人物特寫） | |

## B. G7（接 Netflix，v0.2.0）需要的帳號操作

| 項目 | 說明 | 結果 |
|---|---|---|
| 1. Netflix cookie | `~/.config/nfplay/cookies.json` 已存在（lead 只看了檔名，沒有讀內容），但可能過期。G7 開工前，請使用者在 herdr pane 執行 `nfplay login`，重新貼上 `NetflixId`、`SecureNetflixId`（輸入不顯示）。 | |
| 2. 測試用的 title id | 一集影集（有中文字幕、1080p）與一部電影，各給一個 id 或網址。G7 的驗收、Q-VTT-TSMAP（字幕時間偏移）、REQ-PLAY-101（Netflix 效能）都用同一集。 | |
| 3. 同意 qa 播放 Netflix | qa 每次只播一部，播完確認 license 已釋放。失敗時可能暫時占住 1 個播放名額（E123）。 | |

G7 預計在 G6-SEEK 合併後派工。B 項在那之前準備好即可。
