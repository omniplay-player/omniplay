# qa 報告：D1-HLS

- **Issue／PR：** issue #136，PR #141（合併 commit `072b4a4`）
- **版本：** `072b4a4`，用 `git archive` 取出，在 scratchpad build（07:35）。不是 rc。
- **日期：** 2026-12-15 07:35～08:04
- **執行環境：** 每次都用暫時的 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME`，經主 tree 的 `tools/headless.sh` 與 `tools/lowload.sh --max 4`。只用公開測試內容：Angel One（cenc）、Axinom（cbcs）、Sintel。截圖用程式內的 `shot=`，存在 scratchpad，不進 repo。
- **結論：** PASS（REQ-DSN-020～025，issue 補充 1～3）。另有 1 項不屬於本任務的發現：控制列蓋住字幕的第 2 行。

## 結果

| 條件 | 結果 | 證據 |
|---|---|---|
| 020、021、022 單元測試 | PASS | 依 platform 的 `cargo test`：lib 309 passed，0 failed（合併前 289）。qa 沒有重跑 |
| 022 加密方式 | PASS | Angel One：`encryption cenc`，`[video] path=cdm scheme=cenc`。Axinom：`encryption cbcs`，`[video] path=cdm scheme=cbcs` |
| 023 `test-hls cenc 60` | PASS | 第 1 個畫面 t=0.516，聲音 t=1.026（10 秒內）。往前跳 2 次（30、45），往後跳 2 次（12、4）。log 的請求位置都是分段開頭：影片 28.000、44.000、12.000、4.000。`seek done` 的 `first_pts` 都等於目標。log 沒有解碼錯誤 |
| 023 時間軸 | PASS | `segment 3 after EXT-X-DISCONTINUITY: EXTINF start 8.000s, tfdt 8.000s`（影片），音訊 `tfdt 8.021s`。時間遞增，沒有回到 0 |
| 023 `test-hls cbcs 60` | PASS | 第 1 個畫面 t=0.605。分段請求用 HTTP Range，例如 `Range bytes=3042-64233`，共 29 行。123 個分段都有 `EXT-X-BYTERANGE`。播完 60 秒，`playback over` |
| 024 cbcs | PASS | 60 秒內有畫面。log 沒有 `DecryptAndDecodeFrame status` 錯誤。license 916 bytes。Axinom token 的前 16 個字元在 4 個 log（cbcs、cenc、test-play、regress）都是 0 筆 |
| 025 字幕 | PASS | 字幕軌 4 條（en el fr pt-BR）。t=5 選 en，t=6.116 `subtitles=en shown cues=16`。截圖 `hls-sub1.png`（0:31）、`hls-sub2.png`（0:48）都有英文字幕 |
| 補充 3 regress | PASS | `--base <c99dbd2 的結果>`：`summary pass=16 diff=0`，`load_max=3.03 lowload=1` |
| 補充 3 clippy | PASS | 依 platform 的結果：exit 0 |

- `test-hls cenc` 那 1 次 `lowload=0`（load_max 4.25）。這是功能測試，不是判定量測，所以照樣採用。

## DEF-CDM-PRIVACY 的修正

- `test-hls cbcs` 跑完後，暫時目錄出現 1 個 `common` 檔，和 triage 的情況 C 相同。
- 用同一個目錄執行 `test-play 20`：log 有 `[testcontent] service certificate 709 bytes (CDM privacy mode)`，接著 `key of the low-resolution file usable`。沒有 `no key`，播完 20 秒，結束碼 0。

## 發現：控制列蓋住字幕的第 2 行

- Angel One 是 4:3 的畫面，在 1280x720 的視窗中影片的高度占滿視窗。視窗模式的控制列一直顯示，位置是 y=656～720。
- 2 張截圖的字幕都是 2 行。控制列蓋住第 2 行的下半部，看不清楚。
- Sintel 是寬銀幕，字幕在影片下方的黑邊內，所以之前沒有出現。
- 這是字幕位置的問題，不在本任務範圍。請 lead 判斷是否登錄。

## 原始資料

- 記錄與截圖：scratchpad 的 `ms3.log`、`ms2/cenc.log`、`ms2/cbcs.log`、`ms2/tp-common.log`、`ms2/regress-hls.txt`、`ms2/hls-sub1.png`、`ms2/hls-sub2.png`。
- 腳本：scratchpad 的 `ms2.sh`、`ms3.sh`。
