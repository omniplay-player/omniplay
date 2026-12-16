# qa 報告：DEF-POSTER-CACHE-PATH

- **Issue／PR：** issue #242，PR #243（合併 commit `3771d4b`）
- **版本：** qa 用 `git archive 3771d4b` 自己 build 的 `omniplay`（sha256 開頭 `fa2485801840a454`）。base 是 omniplay-dev `4ec81d7`（海報快取在 `nfview/posters`）。
- **日期：** 2026-12-16（20:37～21:02）
- **判定：** PASS

## 測試條件

- 只用 `--fake tests/fixtures/browse`（取自 `3771d4b`）。沒有送 Netflix 或 Disney+ 的請求。沒有讀使用者的 `~/.cache/`。
- 每次用新的暫時 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`，設 `OMNIPLAY_NO_AUDIO=1`。開視窗的指令加主 tree 的 `tools/headless.sh`。
- 操作：右、下、下、右方向鍵，再按 Q 離開。
- 執行前記下時間，執行後用 `fd -uu -t f --newer <時間>` 依目錄列出新檔。Mesa、RADV 與 PulseAudio 的檔案不列入。

## 結果

| 驗收 | 情況 | 結果 |
|---|---|---|
| 1、3 | `cargo test --release --locked` | exit 0。lib 583 passed、4 ignored、0 failed（合併前 582）。`omniplay` 執行檔 19 passed。`poster::tests` 13 個都是 ok，含 `cache_dir_paths` |
| 比較用 | base，有設 `XDG_CACHE_HOME` | exit 0。log `poster cache <暫時目錄>/xc/nfview/posters`。新檔：`nfview/posters/` 29 個 |
| 2 | 新版，有設 `XDG_CACHE_HOME` | exit 0。log `poster cache <暫時目錄>/xc/omniplay/posters`。新檔：`omniplay/posters/` 29 個，`nfview/` 0 個 |
| 2 | 新版，沒有設 `XDG_CACHE_HOME` | exit 0。log `poster cache <暫時 HOME>/.cache/omniplay/posters`。新檔：`.cache/omniplay/posters/` 29 個，`nfview/` 0 個 |
| 2 | 新版，`XDG_CACHE_HOME` 是空字串 | 和沒有設定相同：`.cache/omniplay/posters/` 29 個，`nfview/` 0 個 |
| lead 決定 99 | 新版，先在 `nfview/posters/` 放 29 個海報檔，修改時間設成 2026-12-10 12:00 | exit 0。新海報寫到 `omniplay/posters/`（29 個，重新下載，沒有用舊檔）。舊目錄仍是 29 個檔，sha256 0 個差異，修改時間都是 2026-12-10 12:00 |
| 其他新檔 | 5 次 | 都只有 `omniplay/catalog/<服務>/<雜湊>/`（各 1 個）與設定目錄 `omniplay/` 1 個。base 與新版相同 |
| 行為不變 | base 與新版（有設 `XDG_CACHE_HOME`） | 去掉數字與 `poster cache` 行後，log 0 行差異 |
| REQ-MSV-061 | 用 REQ-MSV-061 的 2 個搜尋式搜尋 5 個 log | 0 個檔案 |

- platform 的報告是 47 個海報檔，qa 是 29 個。差異來自操作不同（platform 有選片播放），qa 只移動焦點。
- 第 1 次執行時 `fd --newer` 參數寫錯（給了檔名），沒有列出新檔。qa 改成時間字串後重跑 browse 的 5 次（21:01～21:02），上表是重跑的結果。

## 沒有驗證的項目

- clippy、docs 的 sttc lint、regress：qa 沒有重跑，以 platform 的結果為準（`docs/test-reports/DEF-POSTER-CACHE-PATH.md`）。
- 使用者真實的 `~/.cache/nfview/posters/`：qa 不讀使用者的快取。用 rc 第 1 次啟動時會重新下載海報，舊目錄留著，使用者可以自己刪除。
