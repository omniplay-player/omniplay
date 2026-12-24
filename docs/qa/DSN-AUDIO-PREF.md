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

## v0.19.0-rc.3 試驗（不是正式驗收）

- **版本：** v0.19.0-rc.3（`f72fd1ef`），`~/.local/bin/omniplay-rc`。含 DSN-AUDIO-PREF-R2。
- **日期：** 2026-12-24
- **結果：** 命令列播放路徑會印這 1 行，格式正確。值是否符合設定檔，這次無法確認。

### 方式

- 租約：RC0190-RC3-DSN（Disney+），13:21 歸還。播放 1 次，browse 1 次（不播放）。
- 選片：網頁版的電影頁取 1 部有「提供配音」標記的片 `entity-8b489955-…`。播放前開詳細頁，沒有「繼續觀賞」。
- 指令：主 tree 的 `tools/headless.sh` 加 rc.3 的 `play entity-<id>`。播 12 秒，按 `q` 結束。有音訊（送到 nfnull）。

### 結果

| 項目 | 結果 |
|---|---|
| 主播放清單的音軌 | `audio 2 (en,cmn-TW)` |
| log 的預設音軌 | `[disney] audio default lang=en source=en`。只有 1 行，沒有片名與設定檔名稱 |
| 播完 | `license released`，`decode_errors=0` |

### 待確認

- omniplay 現在用的 Disney+ 設定檔是 #2。browse 的 log：`profile service=disney remembered #2`、`#2 in use`。
- 上一輪用 #3，#3 的 `playbackLanguage` 是 `cmn-TW`。網頁版的 `me` 只回目前設定檔（#3）的語言，#2 的語言讀不到。
- `source=en` 表示 #2 沒有設定語言，或語言不在這部片的音軌裡。2 種情況都符合規則。
- 要確認 `source=profile`，最終 rc 要用語言已知的設定檔播 1 次。換設定檔要 PIN，由 lead 安排。

### 最終 rc 的驗法（lead 決定，2026-12-24）

- 設定檔維持 #2，不切換。qa 不輸入 PIN，也不改設定檔。
- 網頁版 9336 的目前設定檔是 #2 時，才用 `me` 讀語言代碼。
- 選 1 部有這個語言的音軌、沒有進度的片播放，預期 `source=profile`。
- A 片（`entity-367ee1b6-…`）在 13:16 的詳細頁有「繼續觀賞」，現在有進度，不能用。
- 讀不到 #2 的語言時，只記錄 `source`，不判 FAIL。驗收依據是 `cargo test` 的 (a)～(f)，加上命令列印出的 log 行。

## v0.19.0-rc.4 驗收（最終 rc）

- **版本：** v0.19.0-rc.4
- **執行檔：** `omniplay-rc`，`omniplay 0.1.0 (043bc511)`。rc.3 到 rc.4 只改 `src/catalog.rs`、`src/catalog_pinot.rs`（UX-NAV-GENRE-R3）。預設音軌的程式碼和 rc.3 相同。
- **租約：** RC0190-RC4-DSN（Disney+），2026-12-24。設定檔維持 #2，沒有切換，沒有輸入 PIN。

| 項目 | 結果 | 判定 |
|---|---|---|
| browse 路徑印預設音軌的 log | 第 3 次 browse 播 `entity-bab75bd2-…`：`[disney] audio default lang=cmn source=fallback` | PASS |
| 命令列路徑印預設音軌的 log | rc.3 試驗：`[disney] audio default lang=en source=en`（同 1 份程式碼） | PASS |
| `source=profile` | 這次是 `source=fallback`。網頁版的設定檔 #2 的語言沒有讀（沒有開網頁），所以不能判斷應該是哪個值 | 不能判定 |
| 單元測試 (a)～(f) | 照決定 191 不在本機重跑。依據是 platform 的 rc 報告 `docs/releases/v0.19.0-rc.4.md`（build／test PASS） | PASS |

- 照 lead 決定（`handoff/RC-v0.19.0-pm.md` 第 5 節）：讀不到設定檔 #2 的語言時，只記錄 `source`，不判 FAIL。驗收依據是單元測試與印出的 log 行，pm 判定時註明。
- **判定：** PASS（log 行與單元測試）。`source=profile` 沒有確認到。
