# qa：TD-CDM-MULTISESSION

- Issue：#1031（PR #1032）
- 合併 commit：`2ff33772`（`src/cdm.rs`，CDM 路徑）
- 執行檔：main `2ff33772`，用 `git archive` 取出後 build release。
- 日期：2026-12-28
- 判定：PASS。限制見第 4 節。
- 行為的依據：作者在 2026-12-26T17:17:59Z 的更新留言（`Drop` 只 destroy）。PR 內文第 1 版的寫法不採用。

## 1. 決定 222 播放檢查

指令：`yt-play aqz-KE-bpKQ 20`，登入與匿名各 1 次。

| 次 | 結束碼 | 畫面 | 掉幀 |
|---|---|---|---|
| 登入 | 0 | 1102 | 52（4.51%） |
| 匿名 | 0 | 1122 | 19 |

- 判定：PASS（結束碼 0，有畫面）。
- 掉幀比平常多。這 2 次和 APPLETV-PROGRESS-OBS 的 Apple TV 播放同時執行，負載較高。

## 2. 方式（Netflix 與 Disney+）

- 租約：
  - Netflix 是 TD-CDM-MULTISESSION，Disney+ 是 TD-CDM-MULTISESSION-DSN。
  - 第 1 輪是 01:58～02:28 的租約，第 2 輪是 02:05～02:20 的租約。
  - 2 輪結束後都已歸還。
- 指令：主 tree 的 `tools/nflease.py run [--service disney] -- tools/headless.sh <執行檔> play <id>`。
- 結束：`NFVIEW_UI_SCRIPT='30:key=q'`，在第 30 秒按 `q`。
- 片子：
  - Netflix：81205851。
  - Disney+：電影 `entity-35ee3632-…`（DSN-AUDIO-PREF 的 B 片）。
- 每個服務播 2 次。第 2 次用來確認第 1 次的 license 已經釋放，沒有 E123。
- 第 1 輪的第 2 次沒有播：和前一次只隔 296 s 與 280 s，`nflease.py` 回 `LEASE FAIL`（間隔要 300 s）。第 2 輪重新領租約補播。
- log 寫檔前過濾查詢參數與長字串。4 份 log 都沒有 cookie、token。

## 3. 結果

| 次 | 時間 | 結束碼 | `[cdm] session opened` | license | 畫面 | E123 |
|---|---|---|---|---|---|---|
| Netflix 1 | 01:58:58～01:59:34 | 0 | 2 次，都是 `n=1` | `license ok: 2 usable key(s)`、`license released` | 681，掉 0 | 無 |
| Disney+ 1 | 01:59:34～02:00:11 | 0 | 1 次，`n=1` | `license released` | 686，掉 0 | 無 |
| Netflix 2 | 02:05:15～02:05:51 | 0 | 2 次，都是 `n=1` | `license ok: 2 usable key(s)`、`license released`（`release_ms=454`） | 682，掉 0 | 無 |
| Disney+ 2 | 02:05:51～02:06:24 | 0 | 1 次，`n=1` | `license released`（`release_ms=6`） | 686，掉 0 | 無 |

- 4 次都是 `cdm: nonmono=0 decode_errors=0`。
- 4 次都由 `quit via=Q` 結束，結束時沒有當機。
- 4 次的 log 都沒有 `[cdm] session closed`。播放結束時，程式沒有對 session 送 `CloseSession`，`Drop` 只 destroy。這和更新留言的行為一致。main 的 `src/` 在 `cdm.rs` 以外沒有呼叫 `Cdm` 的 `close_session` 與 `close_all`（`rg` 查過）。
- Netflix 的 2 個 session：
  - 第 1 個在 manifest 之前開。
  - 第 2 個在 `playing title` 之後開。
  - 2 個都印 `n=1`，所以各屬於不同的 `Cdm`。前一個 `Cdm` 結束時只 destroy。
- Netflix 2 次都是 `[events] start position=0 ok`。第 1 次播了約 30 s，帳號在這部片的觀看位置可能已經改變。

## 4. 限制

- Netflix 與 Disney+ 每部片只有 1 個 license，1 個 `Cdm` 只開 1 個 session。這次沒有出現「1 個 `Cdm` 同時開多個 session」（`n=2` 以上）的情況。
- 多個 session 同時開的情況，要用每把金鑰 1 個 license 的服務實測，例如 Apple TV。這次沒有測。
- `Drop` 只 destroy 的確認只看 log：沒有 `session closed`、結束碼 0、下一次沒有 E123。沒有看 CDM 內部的呼叫。
