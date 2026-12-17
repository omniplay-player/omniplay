# 測試報告：PLAY-VOLUME-REMEMBER

- **Issue／PR：** issue #301，PR #304（head `632e26c`）
- **Review：** PASS（issue #301 lead 留言）
- **合併 commit：** `bd5e42a`（`tools/issue.py merge 304`）
- **版號線：** v0.5.0
- **日期：** 2026-12-17

## 改動檔案（合併 commit 相對 main）

```
 docs/usage.md   |  10 ++++++
 src/settings.rs | 109 ++++++++++++++++++++++++++++++++++++++++++++++++++++++++
 src/ui.rs       |  55 ++++++++++++++++++++++++++++
```

播放器記住音量與靜音（REQ-PLAY-034）。值存在 `settings.json` 的 `volume`、`muted`。音量改變後 0.5 秒沒有再改變才存。離開播放時有沒存的改變就存 1 次。值不能用時用預設值（100、不靜音），log 印 1 行警告。

## 檢查程序

1. 合併前確認 PR head 是 `632e26c`。`git merge-tree` 對 main 沒有衝突。
2. 合併經 `tools/lowload.sh --max 99 --hold 1` 取得 `nfperf.lock` 後執行（等待 1 s），再執行 `tools/issue.py merge 304`。
3. 從 `../wt/platform-merge` 複製執行檔。它的 `src`、`tests`、`Cargo.*` 和合併 commit 相同。
4. 照 issue #301 驗收 1，用新執行檔執行 `tools/headless.sh <新> test-play <秒>` 10 次。用主 tree 的 `tools/headless.sh`，`NFVIEW_AUDIO_STATS=1`。10 次共用同一個暫時的 `HOME` 與 `XDG_*`，用來檢查下次播放的音量。按鍵用 `NFVIEW_UI_SCRIPT`。
5. 用 `tools/regress.sh` 比較新執行檔與前次結果（DEF-DSN-EPNUM 合併後）。

只播 Sintel。platform 沒有送 Netflix 或 Disney+ 的請求。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| build、test、clippy | `tools/issue.py merge 304`（platform-merge） | 都通過。lib 760 passed，4 ignored，0 failed（前次 758）。`omniplay` 執行檔 23 passed。log `docs/test-reports/.merge-PR-304.log` |
| 合併與 push | 同上 | `MERGED PR #304 (PLAY-VOLUME-REMEMBER) as bd5e42a; pushed main` |
| 驗收 2 | `settings_int_round_trip_and_types`、`settings_saved_volume_defaults` | 都是 ok |
| (1) 沒有存過 | `5:key=q` | `warning: saved volume not used (no saved volume); default used`，`volume restored=100 muted=false` |
| (2) 下鍵 3 次 | `2:key=down;2.2:key=down;2.4:key=down;5:key=q` | `volume=70% ... via=down`，`volume saved=70 muted=false`。`settings.json` 權限 600，內容 `muted` false、`volume` 70 |
| (2) 下次播放 | `5:key=q` | `volume restored=70 muted=false`，`[audio] stats ... gain=0.70` |
| (3) 靜音 | `2:key=m;3:key=q`，再播 `4:key=m;8:key=q` | `volume saved=70 muted=true`。下次播放 `volume restored=70 muted=true`，`gain=0.00`。按 `M` 後 `output=70%`，`gain=0.70` |
| (4) 拖動滑桿 | `2:move=1000,695;2.5:drag=1067,695,-73,0;5:key=q` | 滑桿 11 行，從 100% 到 30%。`volume saved` 只有 1 行，值是 30 |
| (5) 值超出範圍 | `volume` 改成 150 | `warning: saved volume not used (volume 150 is not 0 to 100); default used`，`restored=100` |
| (5) 型別錯誤 | `volume` 改成字串 | `warning: saved volume not used (volume: not an integer); default used`，`restored=100`。警告沒有檔案內容 |
| (6) 其他鍵保留 | 檔案有 `other`（巢狀）與 `sub_twterms`，下鍵 1 次 | `volume saved=40`。`other`、`sub_twterms` 照舊 |
| 離開時補存 | `3:key=down;3.1:key=q` | `quit via=Q` 之後 `volume saved=30 muted=false` |
| log | 10 次執行 | 結束碼都是 0。`panic` 0 行 |
| regress | `tools/regress.sh --bin <新> --base <前次>` | `summary pass=16 diff=0`。`load_max` 是 72.38 |
| 執行檔大小 | `ls -l` | 前次 30948016 bytes，改後 30950656 bytes，多 2640 bytes |

## 沒有驗證的項目

- 驗收 4：在 Netflix 改音量後開 Disney+，音量沿用。反過來也測 1 次。由 qa 實測。
