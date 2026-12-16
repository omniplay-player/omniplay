# 測試報告：TD-SUB-TWTERMS

- **Issue／PR：** issue #252，PR #255（head `66d53e1`）
- **Review：** PASS（issue #252 lead 留言）
- **合併 commit：** `e4d902a`（`tools/issue.py merge 255`）
- **版號線：** v0.5.0
- **日期：** 2026-12-17

## 改動檔案（合併 commit 相對 main）

```
 docs/usage.md                                   |  41 +-
 src/bin/omniplay/commands/mod.rs                |   3 +
 src/bin/omniplay/main.rs                        |   4 +-
 src/lib.rs                                      |   2 +
 src/opencc/LICENSE                              |  56 ++
 src/opencc/README.md                            |  35 +
 src/opencc/TWPhrases.txt                        | 825 ++++++++++++++++++++++++
 src/opencc/TWVariants.txt                       |  55 ++
 src/opencc/TWVariantsPhrases.txt                |  29 +
 src/player_menu.rs                              |  72 ++-
 src/settings.rs                                 | 125 ++++
 src/subs.rs                                     |  44 +-
 src/subs_twterms.rs                             | 532 +++++++++++++++
 src/subs_twterms.tsv                            |  14 +
 src/ui.rs                                       |  34 +-
 tests/fixtures/subs/twterms/                    | 6 個檔
```

## 檢查程序

1. 合併前確認 PR head 是 `66d53e1`。`git merge-tree` 對 main 沒有衝突。
2. 合併經 `tools/lowload.sh --max 99 --hold 1` 取得 `nfperf.lock` 後執行（等待 11 s），再執行 `tools/issue.py merge 255`。
3. 從 `../wt/platform-merge` 複製執行檔。它和合併 commit 只差 `AGENTS.md`，`src` 相同。
4. 跑 PR #255「實機」表的第 1～5、8 項。用主 tree 的 `tools/headless.sh` 執行 `test-play 8`，播放 Sintel 與本機字幕。暫時的 `HOME` 與 `XDG_*`，`OMNIPLAY_NO_AUDIO=1`。正體中文字幕加 `--sub-lang zh-TW`（見下方「給 qa」）。
5. 用 `tools/regress.sh` 比較新執行檔與前次結果（TD-DSN-LOGIN-INPUT 合併後）。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build、test、clippy | `tools/issue.py merge 255`（platform-merge） | 都通過。lib 667 passed，4 ignored，0 failed（前次 653）。`omniplay` 執行檔 20 passed。log `docs/test-reports/.merge-PR-255.log` |
| 合併與 push | 同上 | `MERGED PR #255 (TD-SUB-TWTERMS) as e4d902a; pushed main` |
| 1：不設參數 | `--subs zh-TW.vtt --sub-lang zh-TW` | `subs twterms on lang=zh-TW changed=9` |
| 2：參數關閉 | 加 `--sub-twterms off` | `subs twterms off lang=zh-TW` |
| 3：環境變數關閉 | `OMNIPLAY_SUB_TWTERMS=0` | `subs twterms off lang=zh-TW` |
| 4：參數優先 | `OMNIPLAY_SUB_TWTERMS=0` 加 `--sub-twterms on` | `subs twterms on lang=zh-TW changed=9` |
| 5：錯誤的值 | `--sub-twterms abc` | `warning: --sub-twterms "abc": use on or off; the next setting is used`，接著 `subs twterms on lang=zh-TW changed=9` |
| 8：英文字幕 | `--subs en.vtt --sub-lang en` | 字幕顯示（`subtitles=en shown cues=2`），沒有 `twterms` 的行，不轉換 |
| 設定檔 | 上面 6 次之後 | 暫時目錄沒有 `omniplay/settings.json`。只有在面板切換時才寫入 |
| log | 6 次 `test-play 8` | 結束碼都是 0。`panic` 0 行 |
| regress | `tools/regress.sh --bin <新> --base <前次>` | `summary pass=16 diff=0`。`load_max` 是 21.72 |
| 執行檔大小（review N1） | `ls -l` | 前次 30580728 bytes，改後 30663560 bytes，多 82832 bytes |

## 給 qa

- REQ-PLAY-059 的驗收指令要加 `--sub-lang zh-TW`（sa 已在 6476f16 補上）。預設語言是 `zh-Hant`，和檔名 `zh-TW` 不同，不加時字幕關閉。

## 沒有驗證的項目

- 第 6、7 項（面板的按鍵切換、切換後寫入 `settings.json` 並在下次執行讀回）：以 PR #255 的實機結果與 `cargo test` 為準。由 qa 實測。
- Netflix 與 Disney+ 的正體中文字幕：由 qa 實測。
