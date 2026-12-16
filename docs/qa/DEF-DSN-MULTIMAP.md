# qa 報告：DEF-DSN-MULTIMAP

- **Issue：** issue #210（合併 commit `3f21231`）
- **版本：**
  - 單元測試：`3f21231`，用 `git archive` 取出再 build。
  - 實測：`~/.local/opt/omniplay-dev/c451297/omniplay`（`c451297`，含 `3f21231`）。主 tree 沒有 `target/release/omniplay`。租約只有 30 分鐘，qa 沒有重新 build。
  - 不是 rc。
- **日期：** 2026-12-16
- **租約：** lead 發的 Disney+ 租約（`DEF-DSN-MULTIMAP`，`w1A:p8`）。播放經 `tools/nflease.py run --service disney` 與 `tools/headless.sh`。
- **結論：** PASS（決定 86、triage 第 8 節的結構確認）。

## 結果

| 項目 | 結果 | 證據 |
|---|---|---|
| 新的單元測試 | PASS | `cargo test`：19 個通過，0 個失敗。`multimap_angel_hls`（ignored）另外執行：通過，51.71 秒 |
| 完整的 `cargo test` | PASS | lib 510 passed，3 ignored，0 failed。`omniplay` 執行檔 17 passed |
| 多個 map 都讀到 | PASS | audio 與 video 都是 `5 init segments`（audio 3065 bytes，video 4055 bytes），各有 `map 1/5` 到 `map 5/5` |
| discontinuity 數 | PASS | audio 與 video 都是 `4 after EXT-X-DISCONTINUITY`，等於 map 數減 1 |
| 各段的 key | PASS | video 5 段都是 `keys cenc`。audio 5 段都是 `keys clear`。同一軌沒有混用加密方式 |
| 不支援的情況沒有出現 | PASS | 沒有 TS 分段、加密方式混用、`key not in the license` 的錯誤 |
| 開始播放 | PASS | 開始後 4 秒出現第 1 行 `[engine] hls video segment`。license 674 bytes |
| license 釋放 | PASS | Ctrl-C 後 `license released`，`release_ms=835`。nflease 記錄播放結束 |
| 簽章與 email | PASS | 過濾後的行 `rg 'hmac=\|psid=\|aid=\|did=\|eyJ\|Bearer'`：0 筆。email：0 筆 |

## 結構（過濾後）

```
[hls] master: 6 variants; video 1280x720 avc1.64001f,mp4a.40.2 6466 kbit/s; audio 5 (ja,ko,pt-BR,es-419,th); subtitles 19; encryption cenc
[engine] hls <audio>.m3u8: 515 segments (0 with EXT-X-BYTERANGE, 4 after EXT-X-DISCONTINUITY), 4061.333s, 5 init segments 3065 bytes
[engine] hls audio map 1/5: segments 1-506 (4021.1s), keys clear
[engine] hls audio map 2/5: segments 507-508 (8.1s), keys clear
[engine] hls audio map 3/5: segments 509-510 (8.1s), keys clear
[engine] hls audio map 4/5: segments 511-512 (8.1s), keys clear
[engine] hls audio map 5/5: segments 513-515 (16.1s), keys clear
[engine] hls <video>.m3u8: 515 segments (0 with EXT-X-BYTERANGE, 4 after EXT-X-DISCONTINUITY), 4061.057s, 5 init segments 4055 bytes
[engine] hls video map 1/5: segments 1-510 (4021.0s), keys cenc
[engine] hls video map 2/5: segments 511-511 (8.0s), keys cenc
[engine] hls video map 3/5: segments 512-512 (8.0s), keys cenc
[engine] hls video map 4/5: segments 513-513 (8.0s), keys cenc
[engine] hls video map 5/5: segments 514-515 (16.0s), keys cenc
```

- qa 把播放清單的檔名換成 `<audio>`、`<video>`，拿掉 `dir` 欄位。
- audio 與 video 每段的長度相同：4021 秒、8 秒、8 秒、8 秒、16 秒。分段數不同（audio 1 個分段 4 秒，video 1 個分段 8 秒），每段的分段範圍也不同。
- 順序：第 1 段是正片長度。之後 4 段都很短，在正片之後。triage 3.3 節寫配音卡（`DUB_CARD`）在正片之後，和這個順序相符。這部片沒有片頭的短段（`BUMPER`）。

## 沒有驗證的項目

- 各段的種類名稱：log 的 `dir` 只印最後 12 個字元，這部片的路徑是 id，看不出 `MAIN` 或 `DUB_CARD`。qa 只依長度與順序判斷。
- `[video] path=cdm`：qa 照 triage 第 8 節，在第 1 個 video 分段就停，沒有到解碼的 log 行。CDM 已取得 license。
- 播到第 2 段以後（約 4021 秒）的 init 切換：實測沒有播到。以單元測試（`fetcher_sends_init_at_each_part`、`multimap_angel_hls`）為準。

## 原始資料

- scratchpad 的 `mm86-run.sh`、`mm86-lines.txt`（過濾後）。原始的 stderr 只留在 scratchpad，不進 repo。

## v0.4.0-rc.1 重測

- **版本：** v0.4.0-rc.1（`526e24b`）
- **執行檔：** `~/.local/bin/omniplay-rc`（`/home/foxdie/.local/opt/omniplay/v0.4.0-rc.1/omniplay`，sha256 開頭 `7948add908d8798e`）
- **判定：** PASS（不用帳號的範圍）
- **日期：** 2026-12-17 00:33～00:44
- **執行環境：** 每次用新的暫時 `HOME` 與 `XDG_*`，設 `OMNIPLAY_NO_AUDIO=1`。開視窗的指令加主 tree 的 `tools/headless.sh`。只用公開測試內容（Angel One、Axinom）。load 18.33～37.65。沒有對 Disney+ 送請求。log 取自 D1-PLAY 與 D1-PROFILE 的 rc 重測。

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| 新的單元測試、完整的 `cargo test` | PASS | rc 的 `cargo test --release --locked`（platform，`docs/releases/v0.4.0-rc.1.log`，`526e24b`）：lib 587 passed，0 failed，4 ignored。omniplay bin 19 passed。rc 沒有跑 clippy，clippy 以合併時 platform 的結果為準 |
| `multimap_angel_hls`（ignored） | PASS | rc 的 `cargo test --release --locked`（platform，`docs/releases/v0.4.0-rc.1.log`，`526e24b`）：lib 587 passed，0 failed，4 ignored。omniplay bin 19 passed。rc 沒有跑 clippy，clippy 以合併時 platform 的結果為準 |
| 單一 map 的 HLS（Angel One cenc） | PASS | `test-hls cenc 30`：audio 與 video 都是 `1 init segments`（audio 1042 bytes，video 1096 bytes），`map 1/1: segments 1-15 (60.0s)`，`1 after EXT-X-DISCONTINUITY`。結束碼 0，`decode_errors=0` |
| 單一 map 的 HLS（Axinom cbcs，`browse --fake` 的 Disney+ 播放） | PASS | audio 與 video 都是 `1 init segments`，`map 1/1: segments 1-123 (734.2s), keys cbcs`。`license released` 1 次 |
| log 不含簽章與 token | PASS | 本次所有 log 搜尋 `eyJ`、`Bearer <字>`、`hmac=`、`psid=`、`aid=`、`did=`：0 個檔 |

- `src/engine.rs` 從 `3f21231` 到 `526e24b` 只有 1 個 commit（`9594505` DEF-DSN-MULTIMOOF）。`src/hls.rs` 沒有改動。

### 沒有重測的項目

- 多個 map 的真實串流（5 個 init、各段的 key、開始播放、license 釋放）：要 Disney+ 帳號與租約。qa 的帳號清單（qa-to-qa2-rc040.md 第 5 節）沒有列本任務。

### 帳號實測（qa，第 2 段）

- **租約與執行檔：** 第 2 段 `RC-v0.4.0-seg2`。`omniplay-rc`（sha256 開頭 `7948add908d8798e`），經主 tree 的 `tools/headless.sh`。使用者的 `omniplay-dev browse`（PID 22373）執行中，照決定 107 第 6 項不算佔用。
- DSN-SYNC-1 第 2、3 次播 DEF-DSN-MULTIMAP 那一集（2026-12-17 01:59～02:10）。
- **判定：** PASS

| 項目 | 判定 | 證據 |
|---|---|---|
| 5 個 map | PASS | video 與 audio 都是 `5 init segments`，`4 after EXT-X-DISCONTINUITY`。`map 1/5`～`map 5/5`，video 的 key 都是 `cenc` |
| 播放 | PASS | 第 2 次 303.07 秒，`shown=7254 dropped=0`，`decode_errors=0`，`license released` |
| 跳到後段 | PASS | 第 3 次跳到 2495 秒：`frame_ms=551 resume_ms=588`，`license released` |
| 其他 map 數 | PASS | b 2 個 map，d 4 個 map，e 1 個 map，都播放正常 |
