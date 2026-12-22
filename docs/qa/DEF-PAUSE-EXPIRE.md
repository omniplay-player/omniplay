# qa 報告：DEF-PAUSE-EXPIRE

- **Issue：** #444（PR #446）。合併 commit `6ead2922`（0.7.0）。
- **驗收：** 交接單 `wt/lead-build/pause-expire-fix.md` 第 6 節第 4 點（Netflix 短租約）。第 1～3 點由 platform 與 review 驗證，見 `docs/test-reports/DEF-PAUSE-EXPIRE.md`。
- **判定：** PASS（第 4 點）
- **版本：** v0.7.0-rc.1（`db917099`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `31af36fd17610953`）
- **日期：** 2026-12-22 21:02（pe1）
- **租約：** `RC-v0.7.0`（lead 發，到 21:39）。qa 在 21:05 歸還。
- **執行方式：** `tools/nflease.py run -- tools/headless.sh omniplay-rc play 81697781`。設 `NFVIEW_INJECT_EXPIRED=resume`、`OMNIPLAY_NO_AUDIO=1`、`NFVIEW_UI_LAYOUT=1`。腳本：第 30 秒 `space`（暫停），第 40 秒 `space`（播放），第 68 秒 `q`。
- **片：** 81697781（81697769 的第 1 季第 7 集）。這部影集的書籤在第 6 集（r3 的 `play pick season=1 episode=6 id=81697780`），第 7 集還沒開始。播放後第 7 集的書籤約在 53 秒。
- **log：** 寫檔前過濾 `eyJ`、`Bearer` 與 URL。只在 qa scratchpad，不進 repo。

## 結果

| 驗收 | 結果 |
|---|---|
| `[netflix] expiry` 1 行 | `[netflix] expiry manifest_s=43198 license_s=43199`（約 12 小時）。這是有效時間的第 1 筆資料 |
| 暫停 | `pause via=space pos=28.714s`，`engage position=28 ok` |
| 判定過期 | `[engine] expired reason=manifest pos=28.714` |
| 按播放 | `license expired reason=manifest pos=28.714: reopen`、`reopen after expiry id=81697781 start_s=28` |
| 舊的引擎結束 | `license released`、`cdm: nonmono=0 decode_errors=0`、`engine finished via=expired report_ms=0 release_ms=188` |
| 新的 manifest 與 license | `manifest ok: movieId 81697781`、`license ok: 2 usable key(s)`、新的 `[netflix] expiry manifest_s=43198 license_s=43199` |
| 重新開始 | `[play] reopen ok`、`seek done target=28.000 first_pts=28.028 frame_ms=1059 resume_ms=1076` |
| 繼續播放 10 秒以上 | 從 28 秒播到 53 秒（`engage position=53 ok`）。第 2 段 `frames: shown=612 dropped=0 (0.00%) span=25.51s` |
| 音軌與字幕 | `next tracks audio=韓語 [原始] audio_match=yes subs=zh-Hant subs_match=yes` |
| 結束 | `license released`、`cdm: nonmono=0 decode_errors=0`、`engine finished via=exit report_ms=0 release_ms=354`、`stop position=53 ok` |
| E123 | 0 行。「網路中斷」「解碼失敗」0 行 |

- 第 1 段：`frames: shown=689 dropped=0 (0.00%) span=29.20s`。
- 舊的引擎先 release，才送新的 manifest。順序和交接單相同。
- 重新開始的位置是 28.028 秒，暫停時是 28.714 秒，相差 0.686 秒。
- 第 5 點（網頁版長時間暫停後的行為）不在本交接單內，沒有做。
