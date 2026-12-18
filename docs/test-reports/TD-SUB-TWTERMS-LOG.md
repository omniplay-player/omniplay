# 測試報告：TD-SUB-TWTERMS-LOG

- **Issue／PR：** issue #353，PR #355（head `655a3453`）
- **Review：** 第 2 次 PASS（issue #353 lead 留言）
- **合併 commit：** `4d1e48d7`（`tools/issue.py merge 355`）
- **版號線：** v0.6.0
- **日期：** 2026-12-18

## 改動檔案（合併 commit 相對 main）

```
 docs/usage.md                    |  25 +++++
 src/bin/omniplay/commands/mod.rs |   3 +
 src/bin/omniplay/main.rs         |   3 +-
 src/subs.rs                      |  15 ++-
 src/subs_twterms.rs              | 207 ++++++++++++++++++++++++++++++++++++---
```

台灣用語轉換新增 1 個預設關閉的選項（REQ-PLAY-064）。開啟後，log 列出換掉的詞對與次數。開啟方式是 `--sub-twterms-log` 或 `OMNIPLAY_SUB_TWTERMS_LOG=1`。

## 檢查程序

1. 合併前確認 PR head 是 `655a3453`，分支的基底是新歷史（`c895a66` 是它的祖先）。`git merge-tree` 對 main 沒有衝突。PR 的 Actions（`linux`、`windows`）都通過。
2. 合併前確認 `git log origin/main..main` 的作者都是 `wusung`。
3. 合併經 `tools/lowload.sh --max 20 --hold 30` 等負載降下來，再執行 `tools/issue.py merge 355`。
4. 從 `../wt/platform-merge` 複製執行檔。它的 `src`、`tests`、`Cargo.*` 和合併 commit 相同。
5. 用新執行檔執行 `test-play --subs tests/fixtures/subs/twterms/zh-TW.vtt`，條件 (10) 改用 `en.vtt`。指令加主 tree 的 `tools/headless.sh`，設 `OMNIPLAY_NO_AUDIO=1`，用暫時的 `HOME` 與 4 個 XDG 變數，8 秒後結束。結束後列出暫時 `HOME` 的檔案。
6. 用 `rg` 數 log 的 `subs twterms on`、`off`、`pair` 行，檢查詞對行的格式與 `-->`。用 Python 確認 `input.txt` 與 `expected.txt` 的句子沒有出現在 log。
7. 用 `tools/regress.sh` 比較新執行檔與前次結果（UX-FLICK-SCROLL 合併後）。

只用測試字幕檔。platform 沒有送服務的請求。

## 結果

| REQ-PLAY-064 | 指令 | 結果 |
|---|---|---|
| (1)～(5) 詞對的產生 | `cargo test` | `twterms_pairs_counted_and_sorted`、`twterms_pairs_one_per_dictionary_match`、`twterms_pairs_skip_exceptions`、`twterms_pairs_limit`、`twterms_pairs_tie_unicode_order`、`twterms_pairs_same_result_and_off_by_default` 都是 ok |
| (6) 不設選項 | `--sub-lang zh-TW` | `subs twterms on` 1 行，`pair` 0 行 |
| (7) 參數 | 加 `--sub-twterms-log` | `on lang=zh-TW changed=9` 之後有 4 行 `pair`，格式都符合。log 沒有語料的句子，沒有 `-->` |
| (8) 環境變數 `1` | `OMNIPLAY_SUB_TWTERMS_LOG=1` | 同 (7)，`pair` 4 行 |
| (8) 環境變數 `abc` | `OMNIPLAY_SUB_TWTERMS_LOG=abc` | stderr 有 `use 1 or 0; the word pair log is off`，`pair` 0 行 |
| (9) 轉換關閉 | 加 `--sub-twterms-log --sub-twterms off` | `subs twterms off` 1 行，`pair` 0 行 |
| (10) 英文字幕 | `en.vtt`，`--sub-lang en --sub-twterms-log` | `on`、`pair` 都是 0 行 |
| (11) 不存設定、不寫 log 檔 | (7) 結束後列檔案 | 沒有 `fake/settings.json`。暫時 `HOME` 只有 GPU 的 shader 快取與 `pulse/cookie`，沒有 log 檔 |
| (12) 說明 | `omniplay --help`、`docs/usage.md` | `--help` 有 `--sub-twterms-log` 與 `OMNIPLAY_SUB_TWTERMS_LOG=1\|0`。`docs/usage.md` 有參數、環境變數與範例 |

(7) 的詞對行：

```
[subs] subs twterms pair 內存 -> 記憶體 x1
[subs] subs twterms pair 服務器 -> 伺服器 x1
[subs] subs twterms pair 網絡 -> 網路 x1
[subs] subs twterms pair 軟件 -> 軟體 x1
```

| 驗收條件 | 結果 |
|---|---|
| 1. REQ-PLAY-064 | 見上表 |
| 2. build、test、clippy | 都通過。lib 860 passed，4 ignored，0 failed（前次 853）。`omniplay` 執行檔 24 passed。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-355.log` |
| 2. regress | `summary pass=16 diff=0`。`load_max` 是 43.45 |
| 2. PR 的 Actions | `linux` pass（2m41s），`windows` pass（2m5s） |
| log | 6 次執行，`panic` 0 行。結束碼 124 是 platform 設的 `timeout` |
| 合併與 push | `MERGED PR #355 (TD-SUB-TWTERMS-LOG) as 4d1e48d7; pushed main`。作者都是 `wusung` |
| 執行檔大小 | 前次 31257136 bytes，改後 31294272 bytes |

## 其他

- `subs_twterms::tests::twterms_speed` 在負載高時失敗過 2 次：R-UXTRAILER 時 52.1 ms，R-DSN-PROGRESS 時 55.0 ms，上限都是 50 ms。2 個 PR 都只改文件。要不要放寬上限，由 lead 決定。
- swe-179 的 worktree 已刪除（分支保留）。它的 scratchpad 有 `target/`（約 1.6 GB），platform 已刪除。
