# regress 項目的 CI 化調查（TD-CI-REGRESS-NOCDM）

來源：lead 決定 191 第 6 點。本文只調查，不改程式。搬移的實作由 lead 另外登錄。

標記：沒有標記的句子是讀程式或實測的結果。**[推論]** 是沒有實測的判斷。

## 1. 結論

- `tools/regress.sh` 有 3 個指令。只有 `test-index video` 不需要 CDM、視窗、音效裝置。
- `test-play`、`test-audio` 都要 CDM。`test-play` 還要視窗，`test-audio` 還要音效裝置。這兩個留在本機。
- 搬到 CI 的項目只有 `index.*` 共 6 個欄位加 `index.exit`。
- `index.*` 的比較規則全部是「完全相同」。基準值是內容決定的固定值，不隨機器效能改變，不需要在 runner 上量基準。
- 有 1 個要 lead 決定的點：`test-index` 會連 `storage.googleapis.com` 下載公開測試內容（第 5 節）。`build.yml` 檔頭寫「no service requests」。

## 2. 逐項表

指令與欄位來自 `tools/regress.sh` 第 98–100 行（執行）與第 116–132 行（欄位）。

| 欄位 | 指令 | 需要 CDM | 需要視窗 | 需要音效裝置 | ubuntu runner 能跑 | 依據 |
|---|---|---|---|---|---|---|
| `play.exit` | `test-play 30` | 是 | 是 | 是（clock 來自音訊，`OMNIPLAY_NO_AUDIO=1` 才改單調時鐘） | 否 | `test_play.rs:73`、`:74`、`:109`；`regress.sh:98` |
| `play.frames` | 同上 | 是 | 是 | 是 | 否 | 同上 |
| `play.dropped_pct` | 同上 | 是 | 是 | 是 | 否 | 同上 |
| `play.p95_err_ms` | 同上 | 是 | 是 | 是 | 否 | 同上 |
| `play.nonmono` | 同上 | 是 | 是 | 是 | 否 | 同上 |
| `audio.exit` | `test-audio 20` | 是 | 否 | 是（`AudioOut::open`） | 否 | `test_audio.rs:39`、`:40`、`:45` |
| `audio.samples` | 同上 | 是 | 否 | 是 | 否 | 同上 |
| `audio.diff_ms` | 同上 | 是 | 否 | 是 | 否 | 同上 |
| `audio.peak` | 同上 | 是 | 否 | 是 | 否 | 同上 |
| `audio.rms` | 同上 | 是 | 否 | 是 | 否 | 同上 |
| `audio.clock_max_ms` | 同上 | 是 | 否 | 是 | 否（本來就只記錄） | 同上；`regress.sh:35` |
| `index.exit` | `test-index video` | 否 | 否 | 否 | 能 | `test_index.rs:1-4`、`:14-77` |
| `index.fragments` | 同上 | 否 | 否 | 否 | 能 | 同上，輸出行在 `:28` |
| `index.duration` | 同上 | 否 | 否 | 否 | 能 | `:42-53` |
| `index.tfdt` | 同上 | 否 | 否 | 否 | 能 | `:74` |
| `index.range_requests` | 同上 | 否 | 否 | 否 | 能 | `:74` |
| `index.range_206` | 同上 | 否 | 否 | 否 | 能 | `:74` |
| `bin`、`commit`、`load_start`、`load_end` | 腳本自己 | 否 | 否 | 否 | 能（只記錄） | `regress.sh:112-115` |

### 2.1 判斷依據

- `test-play`：第 73 行 `cdm::check_or_exit` 說明 Sintel 來源的 license 不是 clear，所以走 CDM 路徑。第 74 行 `Engine::start` 起解碼引擎。第 109 行 `ui::run` 開播放視窗。
- `test-audio`：第 39 行 `cdm::load_or_exit` 載入 CDM。第 40 行 `testcontent::license` 取 license。第 45 行 `AudioOut::open` 開 cpal 輸出。Sintel 英文音訊軌有加密（第 75–84 行走 `c.decrypt`）。沒有 CDM 就沒有 `audio.*` 的任何數字。
- `test-index`：只用 `seek_index::load`、`seek_index::open_from`、`mp4::*`（第 24、60、61、65 行）。檔頭第 4 行寫「No CDM, no decryption, no window」。內容是 Sintel 的影片檔，只讀 `ftyp`、`moov`、`sidx` 與幾個 `moof` 的開頭，不解密 `mdat`。
- 另一個依賴：`regress.sh:48`、`:64` 要求主 tree 的 `tools/headless.sh` 存在，且 `run()` 一律經它執行（第 88 行）。`headless.sh` 要 KWin 與 PipeWire，runner 沒有。CI 版必須跳過它（第 4 節）。

### 2.2 實測

在本機執行 `test-index video`，環境是 `env -i`（沒有 `DISPLAY`、`WAYLAND_DISPLAY`、`XDG_RUNTIME_DIR`，HOME 與 XDG 目錄指到暫存目錄，沒有 CDM 檔）。執行檔是主 tree 的 `target/release/omniplay`（2026-12-17 建置，不是目前的 main）。

| 項目 | 實測值 |
|---|---|
| 結束碼 | 0 |
| 輸出 | `fragments=222`、`duration ... ok`、`tfdt: 10/10 match; range requests: 11 (all 206)` |
| 時間 | 5.5 秒（`time` 的 total），其中索引載入 `load=578ms` |
| CPU | user 0.06 秒、system 0.15 秒 |

結論：沒有顯示、沒有 CDM、沒有音效裝置也能完成。這台機器有 GPU，輸出有一行 `gpu drivers=...`。**[推論]** runner 沒有 GPU，這一行內容會不同，但 `test-index` 不用 GPU，不影響結果。這一點要在第一次 CI 跑時確認。

沒有實測的部分：`test-index` 在 GitHub runner 上的連線時間，以及目前 main 的建置在 runner 上的輸出。

## 3. 基準值

- `index.*` 全部欄位都是「完全相同」（`regress.sh:167-172`）。數值由 Sintel 檔案內容與固定亂數種子（`test_index.rs:12`，`SEED = 0x5EE6`）決定，和機器效能無關。
- 本機實測的基準值（內容固定）：`index.fragments=222`、`index.duration=ok`、`index.tfdt=ok`、`index.range_requests=11`、`index.range_206=all`。
- 做法：把本機實測的結果檔存成 `tools/regress-index.base`，commit 進 repo。CI 用 `--base tools/regress-index.base` 比較。不需要在 runner 上量基準。
- `index.range_requests` 會隨抽樣數改變（`test_index.rs:20`，預設 10 個，實測 11 個請求）。**[推論]** 多出的 1 個是載入索引的請求。改預設值時要同步改基準檔。
- `load=<ms>` 在輸出裡，但 `regress.sh` 不取它，不影響比較。
- `play.*`、`audio.*` 的基準值本來就是本機的值（有 `p95|err|`、`dropped` 這類時間欄位）。不能搬到 runner。**[推論]** runner 是共用的虛擬機，負載與時鐘抖動大，這類欄位會誤判。

## 4. CI job 草稿

不 commit 到 `.github/workflows/`。

做法：不開新 job。在現有 `linux` job 的 `cargo build --release --locked` 之後加 1 個 step。這樣不用再建置一次。

```yaml
      - name: Regress (index only, no CDM, no window)
        run: tools/regress.sh --only index --bin target/release/omniplay --out regress-index.txt --base tools/regress-index.base
      - uses: actions/upload-artifact@v4
        if: ${{ !cancelled() }}
        with:
          name: regress-index
          path: |
            regress-index.txt
            regress-index.txt.log
          retention-days: 7
```

`tools/regress.sh` 要改的地方（另外登錄，本 issue 不改）：

1. 加 `--only index`：只執行 `test-index video`，只印與比較 `index.*`。
2. `--only index` 時不檢查 `headless.sh`（第 64 行），也不經它執行（第 88 行）。
3. `MAIN` 的算法（第 47 行）依賴 `git --git-common-dir`，在 CI 的 checkout 也能用。`--only index` 時不需要 `MAIN`。
4. `--only index` 時，結束碼 2 只看 `index` 這一個指令（第 137 行的迴圈）。
5. 新增檔 `tools/regress-index.base`。
6. 在 `docs/workflow/measure.md` 1.2 節加 `--only` 的說明。

預估時間（**[推論]**，以本機 5.5 秒為底）：

| 項目 | 時間 |
|---|---|
| `test-index video` | 5–15 秒（runner 到 Google 的頻寬與延遲不同） |
| 上傳 artifact | 約 5 秒 |
| 合計 | 不到 30 秒 |

下載量：11 個 Range 請求。**[推論]** 每個請求只讀開頭就關閉連線（`test_index.rs:62-63`，`drop(r)`）。實際位元組數沒有量，第一次 CI 跑時看 log。

## 5. 界線檢查

| 界線 | 結果 |
|---|---|
| CI 不下載 CDM | 符合。`test-index` 不載入 CDM（`test_index.rs:1-4`，沒有 `cdm::` 呼叫）。 |
| 不連任何串流服務 | 要 lead 判斷。`test-index` 連 `storage.googleapis.com/shaka-demo-assets/sintel-widevine/`（`src/testcontent.rs:13-14`）。這是公開測試內容的儲存桶，不是串流服務，不用帳號、不用 license 伺服器。但 `build.yml` 檔頭寫「no service requests」，現有的 CI 沒有對外請求。 |
| 不放需要帳號的測試 | 符合。不用帳號、token、cookie。 |
| 不用 secrets | 符合。草稿沒有 `secrets.`。 |
| 不開視窗 | 符合。 |

風險與緩解：

- 外部儲存桶不可用時，step 失敗。**[推論]** 這會讓 `linux` job 變紅，而 `tools/issue.py merge` 依賴這個 job（`build.yml` 內「tools/issue.py merge needs this job」的註解）。緩解選項有 3 個。由 lead 選。
  - (a) 把 step 放在獨立 job，不當作合併條件。
  - (b) 連線錯誤（`index.exit` 非 0 且沒有輸出欄位）時重試 2 次。
  - (c) 用 `continue-on-error: true`，只在 DIFF 時才標紅。
- 上游改掉 Sintel 檔案內容時，要更新基準檔。這時 CI 報 DIFF，是正確行為。

## 6. 本機保留的項目

| 項目 | 原因 |
|---|---|
| `test-play 30`（`play.*`） | 要 CDM、視窗、音訊時鐘；時間欄位受機器影響（lead 決定 191，第 4.4 節第 5 點） |
| `test-audio 20`（`audio.*`） | 要 CDM、音效裝置；`audio.peak`、`audio.rms` 是解密後樣本的統計 |

## 7. 要 lead 決定的事

1. 允許 CI 連 `storage.googleapis.com` 的公開 Sintel 檔嗎？不允許時，`index.*` 也不能搬。**[推論]** 這時只剩 `cargo test` 內的單元測試能涵蓋 `seek_index` 與 `mp4`。
2. 同意後，選第 5 節的緩解選項 (a)、(b)、(c) 其中之一。
3. 登錄實作任務：改 `tools/regress.sh`、新增 `tools/regress-index.base`、改 `measure.md`、改 `build.yml`（Scope 含 `.github/workflows/`）。審查時檢查 3 點：不用 `secrets.`、不用 `pull_request_target`、`permissions` 只有 `contents: read`。
