# qa 報告：DSN-AUDIO-PREF

- **Issue：** #559（PR #560）
- **合併 commit：** `2ba5b655`（0.19.0）。測試報告 `docs/test-reports/DSN-AUDIO-PREF.md`。
- **執行檔：** main `2ba5b655`，用 `git archive` 取出後 build（33064616 bytes）。
- **日期：** 2026-12-24
- **判定：** FAIL。選音軌的行為 PASS，設定檔的語言沒有改變。`omniplay play` 開始播放時沒有印 `[disney] audio default` 那 1 行。

## 方式

- 租約：DSN-AUDIO-PREF（Disney+），執行 3 次 `tools/nflease.py run --service disney`，09:52 歸還。
- 指令：主 tree 的 `tools/headless.sh` 加 `omniplay play entity-<id>`。每次播 15 秒以內，用 `NFVIEW_UI_SCRIPT` 按 `q` 結束。
- 設定檔：omniplay 與網頁版都用 #3（lead 決定，`disney-profile-lead.md`）。
- 設定檔的語言用網頁版 9336 讀：GraphQL `me` 的回應，只讀語言代碼。CDP 只讀，做完用 `Browser.close` 關閉，沒有登出。
- 播放前：#3 的 `playbackLanguage` 是 `cmn-TW`，`subtitleLanguage` 是 `zh-Hant`。
- 選片：網頁版的電影頁取 2 部。開詳細頁確認沒有「繼續觀賞」，沒有進度。
  - A：`entity-367ee1b6-…`，有「提供配音」標記。
  - B：`entity-35ee3632-…`，沒有這個標記。

## 結果（REQ-DSN-017 (6)）

| 項目 | 結果 | 判定 |
|---|---|---|
| A：有設定檔語言的片 | 主播放清單的音軌 `en,cmn-TW`。面板的目前音軌是 `Taiwanese Mandarin`（`cmn-TW`），和設定檔的語言相同 | PASS |
| B：沒有設定檔語言、有 `en` 的片 | 主播放清單 16 條音軌（`ca,cs,en,…,tr`），沒有 `cmn-TW`。第 1 條是 `ca`，目前音軌是 `English` | PASS |
| 播放中換音軌 | A 的第 3 次執行（有聲音，送到 `nfnull`）：`audio track 1 (English) at 9.186s`，面板的目前音軌變成 `English` | PASS |
| 換音軌後設定檔不變 | 離開後重讀網頁版 `me`：`playbackLanguage` 仍是 `cmn-TW`，`subtitleLanguage` 仍是 `zh-Hant` | PASS |
| log 的 `[disney] audio default lang=… source=…` | 3 次執行的 log 都沒有這 1 行 | FAIL |
| license | 3 次都有 `license released`，沒有 `E123` | PASS |

## 問題：`omniplay play` 沒有印預設音軌的 log

- 這 1 行只在 `browse` 的播放路徑印出：`src/browse.rs` 的 `audio_default_line`，用 `opened.audio_source`。
- `omniplay play` 的路徑沒有用 `audio_source`。所以從命令列播放時沒有這 1 行。
- REQ-DSN-017 寫「開始播放時 log 印 1 行」，沒有限定是從 `browse` 播放。
- 這次沒有從 `browse` 播放 Disney+，所以 `browse` 路徑的 log 沒有實測。

## 其他

- 第 1 次執行設了 `OMNIPLAY_NO_AUDIO=1`。換音軌時印 `audio track=English via=menu ignored (no audio)`，沒有真的換。第 3 次執行拿掉這個變數再做。
- 3 次播放都從 0 秒開始，每次播 10～15 秒。播完 Disney+ 記錄的進度是 3%（`progressPercentage=3`）。A 和 B 現在有進度。
- 截圖：沒有。帳號實測的畫面有服務的內容。
