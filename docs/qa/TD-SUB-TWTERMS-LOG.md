# qa 報告：TD-SUB-TWTERMS-LOG

- **Issue：** #353（PR #355）
- **需求：** REQ-PLAY-064 驗收 (1)～(12)
- **合併 commit：** `4d1e48d7`（0.6.0）。執行檔：用 `git archive` 取出後 build，大小 31294272 bytes，和 platform 的報告相同。sha256 開頭 `a672c7d5f436dc08`。
- **日期：** 2026-12-18 19:18～19:25
- **執行環境：**
  - 每次用新的暫時 `HOME` 與 4 個 `XDG_*`。
  - 開視窗的指令加主 tree 的 `tools/headless.sh`。
  - 設 `OMNIPLAY_NO_AUDIO=1`。
  - 指令是 `test-play 20 --subs tests/fixtures/subs/twterms/zh-TW.vtt --sub-lang zh-TW`，字幕檔取自 `4d1e48d7`。
  - 開視窗 3 秒後按 `q` 結束（`NFVIEW_UI_SCRIPT=3:key=q`）。
  - 只用 Sintel 與測試字幕，沒有送服務的請求。
- **檢查方式：**
  - 計算 `subs twterms on`、`subs twterms off`、`subs twterms pair` 的行數。
  - 用正規表示式 `^\[subs\] subs twterms pair \S+ -> \S+ x[0-9]+$` 檢查每行詞對的格式。
  - 用 `input.txt`、`expected.txt` 的 66 行與 `zh-TW.vtt` 的 2 行字幕文字，在 log 中找整句。
  - 找 `-->`（時間碼）。

## 結果：PASS

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| (1)～(5) 單元測試 | PASS | 引用 `docs/test-reports/.merge-PR-355.log`：`subs_twterms::tests::twterms_pairs_counted_and_sorted`、`twterms_pairs_one_per_dictionary_match`、`twterms_pairs_skip_exceptions`、`twterms_pairs_limit`、`twterms_pairs_tie_unicode_order`、`twterms_pairs_same_result_and_off_by_default` 都是 ok。lib `860 passed; 0 failed; 4 ignored` |
| (6) 不設選項 | PASS | `subs twterms on lang=zh-TW changed=9` 1 行。`subs twterms pair` 0 行 |
| (7) `--sub-twterms-log` | PASS | `on` 那行之後有 4 行詞對，格式都符合（不符合 0 行）。內容見下方。整句 0 行，`-->` 0 行 |
| (8) `OMNIPLAY_SUB_TWTERMS_LOG=1` | PASS | 結果和 (7) 相同：`changed=9`，同樣的 4 行詞對 |
| (8) `OMNIPLAY_SUB_TWTERMS_LOG=abc` | PASS | 有警告 `warning: OMNIPLAY_SUB_TWTERMS_LOG="abc": use 1 or 0; the word pair log is off`。stdout 與 stderr 分開再執行 1 次：警告在 stderr，stdout 0 行。詞對 0 行，結果和 (6) 相同 |
| (8) 補充：`OMNIPLAY_SUB_TWTERMS_LOG=0` | PASS | 沒有警告，詞對 0 行 |
| (9) `--sub-twterms-log --sub-twterms off` | PASS | `subs twterms off lang=zh-TW` 1 行。詞對 0 行 |
| (10) `en.vtt`、`--sub-lang en`、`--sub-twterms-log` | PASS | `subs twterms on`、`off`、`pair` 都是 0 行 |
| (11) 設定與 log 檔 | PASS | (7) 結束後，`$XDG_CONFIG_HOME` 下沒有 `omniplay/` 目錄，所以沒有 `fake/settings.json`。暫時 `HOME` 只有 mesa 的 shader 快取與 `.config/pulse/cookie`。`*.log` 檔 0 個 |
| (12) 說明 | PASS | `--help` 有 `--sub-twterms-log  log each word Taiwan terms changed and its count, any command (env OMNIPLAY_SUB_TWTERMS_LOG=1\|0; default off)`。`4d1e48d7` 的 `docs/usage.md` 在「### 5.2 台灣用語」有參數與環境變數（第 1213、1214 行），「### 5.3」寫明這個變數沒有舊名稱 |

(7) 的詞對：

```
[subs] subs twterms on lang=zh-TW changed=9
[subs] subs twterms pair 內存 -> 記憶體 x1
[subs] subs twterms pair 服務器 -> 伺服器 x1
[subs] subs twterms pair 網絡 -> 網路 x1
[subs] subs twterms pair 軟件 -> 軟體 x1
```

- 4 個詞對的次數都是 1，順序照原詞的 Unicode 順序。
- 詞對只在 stderr。stdout 與 stderr 分開執行時，stdout 的詞對 0 行，stderr 4 行。

## 面板切換（lead 決定 4）

- 腳本：`4:key=a;5:key=arrowdown;6:key=enter;8:key=enter;10:key=escape;11:key=q`，加 `--sub-twterms-log`。
- 結果：

| 時間 | log |
|---|---|
| 開始 | `subs twterms on lang=zh-TW changed=9`，詞對 4 行 |
| t=4.000 | `menu panel open ... twterms=on` |
| t=6.001 | `twterms switch off via=menu-key`，接著 `subs twterms off lang=zh-TW`，詞對 0 行 |
| t=8.001 | `twterms switch on via=menu-key`，接著 `subs twterms on lang=zh-TW changed=9`，再印同樣的 4 行詞對 |

- 整個執行：`on` 2 行，`off` 1 行，詞對 8 行。
- 結束後 `fake/settings.json` 是 `{"sub_twterms": true}`。這是台灣用語本身的設定（REQ-PLAY-057）。沒有詞對 log 選項的欄位。

## 其他

- 9 次執行的結束碼都是 0。
- 每次執行都有 1 行 `[ui] warning: saved volume not used (no saved volume); default used`。這是暫時 `HOME` 沒有音量設定的提示，和本任務無關。
- 「所有指令都有這個參數」：qa 只用 `test-play` 實測，其他指令沒有實測。
- 帳號實測（Netflix、Disney+ 的字幕）不在本次範圍。

## 原始資料

- qa scratchpad 的 `twlog/run.sh`、`twlog/all.sh` 與 `twlog/logs/`（本機，沒有 commit）。

## v0.6.0-rc.1 重測

- **版本：** v0.6.0-rc.1（`ac350aa67`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `cfbbd0cc7c7c384a`）
- **判定：** PASS
- **日期：** 2026-12-21 10:32:36～10:32:44
- **執行環境：**
  - 每次用新的暫時 `HOME` 與 4 個 `XDG_*`。
  - 加主 tree 的 `tools/headless.sh`，設 `OMNIPLAY_NO_AUDIO=1`，加 `timeout 90`。
  - 指令是 `test-play 20 --subs tests/fixtures/subs/twterms/zh-TW.vtt --sub-lang zh-TW`，字幕檔取自 `ac350aa67`。`NFVIEW_UI_SCRIPT=3:key=q`。
  - 只用 Sintel 與測試字幕，沒有送服務的請求。
  - 負載（1 分鐘平均）7.14、6.89。

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| (1)～(5) 單元測試 | PASS | 引用 rc 的 `cargo test`（`docs/releases/v0.6.0-rc.1.log`）：`subs_twterms::tests::twterms_pairs_counted_and_sorted`、`twterms_pairs_limit`、`twterms_pairs_one_per_dictionary_match`、`twterms_pairs_same_result_and_off_by_default`、`twterms_pairs_skip_exceptions`、`twterms_pairs_tie_unicode_order` 都是 ok。lib `925 passed; 0 failed; 4 ignored` |
| (6) 不設選項 | PASS | 結束碼 0。`[subs] subs twterms on lang=zh-TW changed=9` 1 行。`subs twterms pair` 0 行 |
| (7) `--sub-twterms-log` | PASS | 結束碼 0。`on` 那行之後 4 行詞對，和 main 相同（見下方）。格式 `^\[subs\] subs twterms pair \S+ -> \S+ x[0-9]+$` 不符合 0 行。`-->` 0 行。`panic` 0 行 |
| (8) 環境變數 `1`、`abc`、`0` | 引用 main | main 上 PASS。rc 沒有重做 |
| (9) `--sub-twterms off` | 引用 main | main 上 PASS。rc 沒有重做 |
| (10) `en.vtt` | 引用 main | main 上 PASS。rc 沒有重做 |
| (11) 設定與 log 檔 | PASS | (7) 結束後，`$XDG_CONFIG_HOME` 下只有 `pulse/cookie`，沒有 `omniplay/` 目錄。暫時目錄的 `*.log` 檔 0 個 |
| (12) 說明 | PASS | `omniplay-rc --help` 有 `--sub-twterms-log  log each word Taiwan terms changed and its count, any command (env OMNIPLAY_SUB_TWTERMS_LOG=1\|0; default off)`，結束碼 0 |
| 面板切換（lead 決定 4） | 引用 main | main 上 PASS。rc 沒有重做 |

(7) 的詞對：

```
[subs] subs twterms on lang=zh-TW changed=9
[subs] subs twterms pair 內存 -> 記憶體 x1
[subs] subs twterms pair 服務器 -> 伺服器 x1
[subs] subs twterms pair 網絡 -> 網路 x1
[subs] subs twterms pair 軟件 -> 軟體 x1
```
