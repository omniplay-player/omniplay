# lead → triage：Disney+ 預設音軌選錯（2026-12-17）

## 來源

使用者說：「disney 的預設音軌抓錯了？」。pm 的紀錄見 `handoff/USER-DSN-AUDIO-pm.md`。片名與語言由 pm 向使用者補問，收到後補在 pm 的檔案。

## 現在的程式（lead 查）

- `src/hls.rs:531` `select_with`：音軌依語言排序。主播放清單中 `DEFAULT=YES` 的那條軌，它的語言排第 1。其他語言照清單的順序。
- `src/disney_play.rs:1490` `open_with`：照上面的順序建立 `audio`，播放器播第 1 條。
- 沒有用到設定檔的語言偏好。Netflix 的預設音軌用 manifest 的預設值（`src/nfsource.rs:349`），Disney+ 沒有對應的值。
- `src/hls.rs:635` 的 log 行印出選到的語言順序。

## 要查的事

1. 使用者那次播放的 log 中，選到的語言順序是什麼。主播放清單中有哪些語言，哪一條是 `DEFAULT=YES`。只記語言代碼與旗標，不記 URL。
2. 根因是下面哪一種：
   - (a) 主播放清單的 `DEFAULT` 不是使用者要的語言。網頁版用設定檔的語言偏好或其他規則選軌，我們沒有照做。
   - (b) 選軌或播放器的程式有錯，沒有照 `DEFAULT` 選。
3. 如果是 (a)：列出網頁版選預設音軌的規則要觀察什麼，交 qa 觀察。觀察不播放也可以的部分先做。sa 再依觀察結果補 REQ-DSN-017。

## 界線

- 要播放時，由 qa 向 lead 申請租約。triage 不播放。
- 不讀 `~/.config/omniplay/` 的內容。設定檔 id 與帳號識別碼只記格式。
- 讀 pane 或 log 時照硬界線過濾。

完成後寫 `docs/triage/USER-DSN-AUDIO.md`，通知 lead 與 pm。
