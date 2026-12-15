# qa 報告：DEF-HOOK-SVC

- **Issue／PR：** issue #175，PR #177（合併 commit `1ff42b5`）
- **版本：** 主 tree 的 `tools/hooks/display_guard.py`（`1ff42b5`）。只改 `tools/hooks/`。
- **日期：** 2026-12-15
- **做法：** 執行 2 個測試檔。另外寫 1 個 Python 檔（scratchpad 的 `hk.py`），用 23 個指令呼叫 hook 的判斷函式 `decide`。只呼叫判斷函式，沒有執行指令，沒有播放，沒有發放或歸還租約。
- **結論：** PASS（issue #175 驗收 1～3）。

## 結果

| 條件 | 結果 | 證據 |
|---|---|---|
| 1 hook 測試 | PASS | `python3 -I tools/hooks/test_display_guard.py`：`Ran 21 tests`，`OK`（M4 時 18 個） |
| 1 Disney+ 的寫法 | PASS | `https://www.disneyplus%2Ecom/play/<UUID>`、`https://WWW.DisneyPlus.com/play/<UUID>`、`' entity-<UUID>'`、`'\tentity-<UUID>'`：都要 Disney+ 租約，提示寫 `--service disney` |
| 1 Netflix 的寫法 | PASS | `' https://www.netflix.com/watch/1'`、`https://x%2Enetflix.com/watch/1`：要 Netflix 租約 |
| 1 其他網站 | PASS | `https://evil.com/x`：放行 |
| 1 不確定的 host | PASS | `https://%zz/`、`https://`、`https://127.0.0.1/`、`https://[::1]/x`、`ftp://www.netflix.com/watch/1`：不放行，提示「無法判斷播放目標的服務」 |
| 1 租約和服務不符 | PASS | Netflix 租約（`run --` 與 `run --service netflix --`）播 Disney+ 網址：不放行。Disney+ 租約播 `81205851`：不放行。Disney+ 租約播 Disney+ 網址、Netflix 租約播 `81205851`：放行 |
| 2 既有測試 | PASS | hook 測試 21 個 OK。`NF_LEASE_DIR=<暫時目錄> HERDR_BIN_PATH=/bin/true python3 -I tools/test_nflease.py`：`Ran 9 tests`，`OK` |
| 3 不播放 | PASS | 只呼叫判斷函式。真的狀態檔 `~/.local/state/nfplay/` 的修改時間不變（`lease.json` 1797295232） |

## 觀察（不影響結論）

- `https://evildisneyplus.com/x` 要 Disney+ 租約，`https://www.netflix.com.evil.com/watch/1` 要 Netflix 租約。播放器判定這 2 個不是服務的網址（DEF-PLAY-URL）。
  - 原因：`target_services` 照 M4 的規則保留「參數中任何位置有 `netflix.com` 或 `disneyplus.com` 就要那個服務的租約」，註解有寫。
  - 結果偏向保守：多要租約，不會讓沒有租約的播放通過。lead 決定第 1 點寫「其他網域放行」，這 2 個是例外。是否要放行由 lead 判斷。
- `https://user@www.netflix.com/watch/1` 與 `https://www.netflix.com./watch/1` 要 Netflix 租約。播放器會拒絕前者，hook 多要租約，方向也是保守。

## 原始資料

- 判斷函式的結果：scratchpad 的 `hk.py` 輸出，內容在上面的表格。
