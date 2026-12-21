# qa 報告：DOC-AUDIO-PREF-LIMIT

- **Issue：** #391
- **說明：** 合併時沒有 qa 報告。本檔從 v0.6.0-rc.1 的 rc 確認開始。只改 `docs/usage.md` 的文件任務。

## v0.6.0-rc.1

- **版本：** v0.6.0-rc.1（`ac350aa67`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `cfbbd0cc7c7c384a`）
- **判定：** PASS
- **日期：** 2026-12-21
- **方式：** `git show ac350aa67:docs/usage.md`。照 `handoff/RC-v0.6.0-pm.md` 第 2 節第 4 點，只做短的確認。

| 項目 | 判定 | 證據 |
|---|---|---|
| rc.1 的 `docs/usage.md` 有這個任務加的段落 | PASS | 第 330 行「Netflix 的音軌選法（REQ-PLAY-065）：」起有 5 點。第 334 行「在 omniplay 換音軌只對這次播放有效。服務不記住這個選擇。下次播放回到服務記住的語言。」第 335 行「要改預設語言，在網頁版播放時換音軌。」 |
| 和程式的動作相符 | PASS | 同一天 rc.1 的 Netflix 播放（RC-v0.6.0-NF）：`[nfsource] audio default lang=ko index=0 native=yes`，和第 336 行寫的 log 格式相同 |
