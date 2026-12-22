# 測試報告：DEF-PAUSE-EXPIRE

- **Issue／PR：** issue #444，PR #446（head `0321bc14`）
- **Review：** PASS（PR #446 的重審，head `0321bc14`）
- **合併 commit：** `6ead2922`（`tools/issue.py merge 446`）
- **版號線：** v0.7.0（`docs/releases/next.md` 的 0.7.0 目標任務）
- **日期：** 2026-12-22

## 改動檔案（合併 commit 相對 main）

```
 cdm/shim.cpp     |   6 +-
 docs/usage.md    |  42 +++++++
 src/browse.rs    | 110 ++++++++++++++++++
 src/cdm.rs       |  81 ++++++++++++-
 src/engine.rs    | 337 +++++++++++++++++++++++++++++++++++++++++++++++++++++--
 src/netflix.rs   |  46 +++++++-
 src/netinject.rs |  78 +++++++++++++
 src/nfsource.rs  |  19 ++++
 src/ui.rs        | 192 ++++++++++++++++++++++++++++++-
```

- 授權過期的判定：
  - 條件 A：按播放時，現在的時間超過較早的期限減 60 秒。
  - 條件 B：解出畫面後出現 no key，或下載過片段後出現 HTTP 403。
- 判定後，舊的引擎先結束並 release license，再從判定的位置重新開始 1 次。音軌與字幕沿用。
- 重新開始失敗時，顯示「播放授權已過期，重新取得失敗。請關閉視窗後重新播放。」
- `NFVIEW_INJECT_EXPIRED=resume|no-key|http-403` 用來注入過期，每個程序只注入 1 次。

## 檢查程序

1. 合併前確認 PR head 是 `0321bc14`，最新 review 的 head 也是它。分支的基底是新歷史（`c895a66` 是它的祖先）。`git merge-tree` 對 main 沒有衝突。
2. 確認任務在 `docs/releases/next.md` 的 0.7.0 目標任務。pm 的 commit `df7f9fd2` 隨本次合併 push。
3. 確認 PR 的 Actions（`linux`、`windows`）都通過。
4. 合併前確認 `git log origin/main..main` 的作者都是 `wusung`（38 個 pm、sa、lead、qa、triage 的 commit）。
5. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 446`。沒有用 `--force`。
6. 從 `../wt/platform-merge` 複製執行檔。它的 `src`、`tests`、`cdm`、`Cargo.*` 和合併 commit 相同。
7. 用新執行檔執行 `browse --fake tests/fixtures/browse`，3 種注入各做 1 次以上。
   - 指令加主 tree 的 `tools/headless.sh`，設 `NFVIEW_UI_LAYOUT=1` 與 `OMNIPLAY_NO_AUDIO=1`。
   - 視窗 1280×720。
   - 用暫時的 `HOME` 與 4 個 XDG 變數。
   - 搜尋完整片名，開詳細頁，第 10 秒按 `Enter` 播放。
   - 第 20 秒按 `Space` 暫停，第 23 秒按 `Space` 播放。
   - 第 32 秒截圖。第 40 秒按 `Q` 結束播放。
   - e1：`resume`，「燈塔密碼 35」（Sintel，從 600 秒開始）。
   - e2：`resume`，「音軌測試影集」（Angel One，CDM）。
   - e3：`no-key`，「音軌測試影集」。
   - e4：`http-403`，「燈塔密碼 35」。
8. 用 `tools/regress.sh` 比較新執行檔與前次結果（DEF-DETAIL-RIGHTCOL-NF 合併後）。

只用假資料與公開測試內容（Sintel、Angel One）。platform 沒有送服務的請求。

## 結果

第 7 步：

| 測試 | log 順序 | 位置 | 重新開始後 |
|---|---|---|---|
| e1 | `pause via=space pos=605.538s` → `expired reason=manifest` → `license end` → `reopen after expiry id=95034003 start_s=605` → `play end … via=expired license released` → `seek to 605.000s` → `reopen ok` | 605.538 → 605 | 第 32 秒的截圖是 Sintel 的畫面。`Q`：`via=Q license released` |
| e2 | `pause via=space pos=5.801s` → `expired reason=manifest` → `reopen after expiry id=89000301 start_s=5` → `play end … via=expired license released` → `seek to 5.000s` → `reopen ok` | 5.801 → 5 | `next tracks audio=en audio_match=yes subs=off subs_match=yes`。`Q`：`license released` |
| e3 | `video fragment 2: DecryptAndDecodeFrame (injected) status 2 (2 = no key)` → `expired reason=no-key pos=3.480` → `reopen after expiry … start_s=3` → `play end … via=expired license released` → `seek to 3.000s` → `reopen ok` | 3.480 → 3 | 第 32 秒的截圖是 Angel One 的畫面。之後的暫停與播放沒有再注入 |
| e4 | `expired reason=http-403 pos=600.126` → `reopen after expiry … start_s=600` → `play end … via=expired license released` → `seek to 600.000s` → `reopen ok` | 600.126 → 600 | 之後暫停在 606.892，再播放。`Q`：`license released` |

- 4 次的 log 都沒有「解碼失敗」「網路中斷」`network error`、`panic`、E123，也沒有網址。
- e3、e4 在播放開始後幾秒內觸發，不等暫停。第 20、23 秒的暫停與播放發生在重新開始之後。
- 位置都捨去小數，和判定時相差 1 秒以內。

| 驗收條件 | 指令或步驟 | 結果 |
|---|---|---|
| 6.1 單元測試 (a)～(f) | `tools/issue.py merge 446`（platform-merge） | `expiry_condition_a`、`expiry_condition_b_no_key`、`expiry_condition_b_http_403`、`reopen_after_expiry`、`reopen_failure_message`、`expiry_zero_is_none` 都 ok。另有 `no_key_status_is_typed`、`expired_kinds`、`manifest_expiration`、`expiry_line_has_seconds_left_only` ok |
| 6.2 假資料的 3 種注入 | 第 7 步 | 都依序有 `expired reason=…`、`reopen after expiry`、`reopen ok`。位置相差 1 秒以內，音軌與字幕相同 |
| build、test、clippy | 同 6.1 | 都通過。lib passed 1024，failed 0，ignored 4，其他 24 passed，合計 1048（前次 1038）。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-446.log` |
| PR 的 Actions | `gh pr checks 446` | `linux` pass（2m51s），`windows` pass（2m3s） |
| regress | 第 8 步 | `summary pass=16 diff=0`，`load_max` 是 69.91，`lowload=1`（`--max 99 --hold 1`，決定 79） |
| 6.4 Netflix 短租約 | 交 qa | 見「其他」 |
| 合併與 push | 同 6.1 | `MERGED PR #446` 為 `6ead2922`，已 push main。`lowload` 的 `load_max` 是 43.10。issue #444 已關閉 |
| 執行檔大小 | `stat` | 前次 31836944 bytes，改後 31931744 bytes |

## 其他

- 第 6 節第 4 點由 qa 用 Netflix 短租約實測（約 5 分鐘）：
  - 設 `NFVIEW_INJECT_EXPIRED=resume`。播 1 部已經看完或還沒開始的影集。
  - 播 30 秒，暫停 10 秒，按播放。
  - 記下 `[netflix] expiry` 行的 `manifest_s` 與 `license_s`。
  - 確認依序有 `expired reason=…`、`license released`、`manifest ok`、`license ok`、`reopen ok`。
  - 從暫停的位置繼續播 10 秒以上。播完確認 license 已釋放，沒有 E123。
- 本次沒有換音軌與字幕。換軌後重新開始的情況見 PR #446 內文的 Angel One 測試（fr 音軌、nl 字幕）。
- worktree `DEF-PAUSE-EXPIRE-swe-226` 已刪除，分支保留。swe 的 scratchpad 的 `target/`（1.6G）已刪除。
  - `../wt/DEF-PAUSE-EXPIRE-swe-226/` 還有 swe 的 `test-out.txt`，所以目錄沒有刪。
