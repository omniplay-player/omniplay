# qa 報告：TD-VTT-TSMAP-LOG

- **Issue：** #540（PR #541）
- **合併 commit：** `1fb6224a`。測試報告 `docs/test-reports/TD-VTT-TSMAP-LOG.md`。
- **執行檔：** main `09620026`（包含 `1fb6224a`），用 `git archive` 取出後 build（32989928 bytes）。
- **日期：** 2026-12-24
- **判定：** PASS。

## 方式

- 單元測試：在取出的原始碼執行 `cargo test --release --locked --lib subs::`。
- Netflix 實測：Q-VTT-TSMAP 的播放（`docs/qa/NF-OBS-BATCH3.md` 第 69 項）。81205866 播 32 秒，字幕 `zh-Hant`。

## 結果

| 驗收條件 | 結果 | 判定 |
|---|---|---|
| 1. `tsmap` 行 | 2 個字幕檔（`zh-Hant`、`zh-Hans`）都印 `[subs] tsmap none`。有表頭的格式（`mpegts=… local_ms=… applied=no`）：單元測試涵蓋，Netflix 字幕沒有這個表頭 | PASS |
| 2. 前 3 句的開始時間 | `zh-Hant`：`[subs] cue n=1 start_ms=74199`、`n=2 start_ms=83166`、`n=3 start_ms=84751`。沒有字幕文字 | PASS |
| 3. 每個字幕檔 1 次 | 32 秒的播放中，每個字幕檔各 1 組（`tsmap` 1 行、`cue` 3 行），沒有每格重印 | PASS |
| 4. 不改字幕時間 | `applied=no` 是固定值。播放的字幕顯示正常（`subtitles=zh-Hant shown cues=1002`） | PASS |
| 5. 單元測試 | `subs::` 32 個測試都通過（`32 passed; 0 failed`），包含有表頭、沒有表頭、表頭格式錯誤（`[subs] tsmap bad`） | PASS |
| 6. CI 與 clippy | review 與 platform 的項目 | 不適用 |

## v0.19.0-rc.4 驗收（最終 rc）

- **版本：** v0.19.0-rc.4
- **執行檔：** `omniplay-rc`，`omniplay 0.1.0 (043bc511)`。
- **租約：** RC0190-RC4-NF（Netflix，lead 核准），2026-12-24 20:01。
- **片子：** 《怪奇物語》第 1 季第 3 集 `80077370`。播放前用 `catalog episodes` 確認書籤 `-`。
- **指令：** 主 tree 的 `tools/headless.sh` 加 `omniplay-rc` 的播放指令。腳本：第 5 秒 `sub=zh-Hant`，第 33 秒按 `q`。
- **單元測試：** 照決定 191 不在本機重跑。依據是 platform 的 rc 報告 `docs/releases/v0.19.0-rc.4.md`（build／test PASS）。

| 驗收條件 | 結果 | 判定 |
|---|---|---|
| 1. `tsmap` 行 | 3 組字幕都印 `[subs] tsmap none`。Netflix 字幕沒有表頭 | PASS |
| 2. 前 3 句的開始時間 | `zh-Hant`：`cue n=1 start_ms=23440`、`n=2 start_ms=28486`、`n=3 start_ms=32323`。沒有字幕文字 | PASS |
| 3. 每個字幕檔 1 次 | 31 秒的播放中有 3 組（`tsmap` 1 行、`cue` 3 行）。字幕選單有 `zh-Hant`、`zh-Hans`，預讀 2 個檔，第 4 秒前另有 1 組（開始時間 23189、28319、32323）。沒有每格重印 | PASS |
| 4. 不改字幕時間 | `subtitles=zh-Hant shown cues=557`，字幕顯示正常 | PASS |
| 5. 單元測試 | rc 報告 build／test PASS | PASS |
| 6. CI 與 clippy | review 與 platform 的項目 | 不適用 |

- 播放：`start position=0`，`stop position=31`，`license released`，沒有 E123。
- 第 3 組字幕是哪一個檔，log 沒有印語言 [不確定]。
- **判定：** PASS。
