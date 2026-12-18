# 使用者需求：開始播放時的音軌照各服務網頁版的做法（2026-12-18）

- 來源：使用者在唯讀查詢 session（netflix-linux-poc-1a）提出，經該 session 轉給 lead。
- 使用者原話：「音軌還是會一直用第一個，而不是慣用的或是用戶之前選過的」。補充：「不一定要記住，而是要看 netflix、disney 原本作法為主」。執行檔版本未提供。
- 暫定任務 ID：**NF-AUDIO-PREF**（Netflix；pm 登錄時可改）。Disney+ 併入既有的 DSN-OBS-AUD 與 DSN-AUDIO-PREF。

## 現況（該 session 的唯讀查證，lead 已核對程式）

- Netflix：`src/nfsource.rs` 的 `audio()` 選第 1 條 `isNative` 且不是 `ASSISTIVE` 的音軌，沒有就選第 1 條。沒有讀設定檔的語言偏好，也沒有讀 manifest 中可能代表網頁版選擇的欄位。backlog 沒有對應的任務。NF-OBS-NEXT 只有第 14 項（換集），沒有「第 1 次播放選哪條」的觀察。
- Disney+：已有 DSN-OBS-AUD（In Progress）與 DSN-AUDIO-PREF（Pending，條件式），只看設定檔語言偏好與原文語言。
- 換集沿用：PLAY-NEXT-AUDIO 已合併、在 v0.5.0-rc.2，帳號實測在 NF-ACCT-1218 進行中。

## lead 的判斷與安排

1. **規則來源是網頁版：** 照 lead 決定 74，只用網頁版本身會送的欄位與請求。不在本機另外記住每部片的選擇，除非觀察到網頁版也是這樣做（由服務端記住時，照服務端的資料）。
2. **先觀察（pm 列進 `handoff/NF-OBS-NEXT-pm.md`）：**
   - Netflix：(a) manifest 的音軌相關欄位（例如 `defaultTrackOrderList`、`isNative`、每條軌的語言代碼與順序），只記欄位名稱與語言代碼。(b) 網頁版第 1 次播 1 部片時選到的音軌，和設定檔的語言設定的關係。(c) 在網頁版把 1 部片換成非預設的音軌，離開後從詳細頁重播：同一部片與另一部片的預設各是什麼（服務端有沒有記住每部片或設定檔的選擇）。
   - Disney+：同 (b)、(c)，併入 DSN-OBS-AUD（第 21 項那次的 Disney+ 租約）。
   - 每部播 10 秒以內，每播完 1 個確認 license 已釋放。
3. **REQ：** 觀察完成後 sa 寫 Netflix 的 REQ（類似 REQ-DSN-017）。觀察到服務端會記住時，sa 依觀察調整 REQ-PLAY-063 的「從詳細頁重新開始時不沿用」。
4. **派工：** 資料與選軌是 swe 任務。Netflix 與 Disney+ 可以分 2 個任務，避免同時改同一個檔。
5. **使用者的實際情況：** 使用者目前的 `omniplay-dev` 是 `6825803`（12-17 03:03），沒有 PLAY-NEXT-AUDIO。使用者回報的「一直用第一個」可能包含換集的情況，新版已修。lead 另請使用者用新版確認。

版本與順序由 pm 定。

## 補充（使用者，2026-12-18）

- 使用者說 Netflix 與 Disney+ 都能跨平台同步進度。服務端如果也跨裝置記住音軌的選擇（每部片或每個設定檔），照服務的資料選。第 29、30 項的觀察要能分辨這點：在網頁版換音軌後，用 omniplay 的 manifest 或另一個瀏覽器分頁讀，看預設有沒有跟著變。
