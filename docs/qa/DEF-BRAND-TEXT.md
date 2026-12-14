# qa 報告：DEF-BRAND-TEXT

- **Issue：** issue #63（合併 `40ff104`）
- **版本：** main `a959bd1`（含 `40ff104`）
- **日期：** 2026-12-14
- **執行環境：** 主 tree。只讀原始碼與文件，不開視窗，不連網。
- **結論：** PASS。本機項目與真實帳號的失敗訊息都通過。

## 本機結果

| 項目 | 結果 | 證據 |
|---|---|---|
| 1 一行試播 | PASS | `rg -n '[\p{Han}].*Netflix\|Netflix.*[\p{Han}]' src`：0 筆，rg 結束碼 1 |
| 2 訊息保留原因與動作 | PASS | 改動的 3 則訊息只刪除服務名稱，原因與動作不變。見下表 |
| 3 文件與程式一致 | PASS | 3 則新訊息用 `rg -F` 在 `src` 與 `docs/usage.md` 都找得到。`docs/usage.md` 的 sttc lint：`0 finding(s)` |

| 新訊息 | `src` | `docs/usage.md` |
|---|---|---|
| `無法建立播放連線。請檢查網路後重新播放。` | `commands/browse.rs`、`commands/play.rs` | 1 行 |
| `需要登入：找不到登入資料。請先執行 nfplay login，再重新播放。` | `commands/play.rs` | 1 行 |
| `無法連線到服務，或登入已失效。請檢查網路；仍然失敗時，執行 nfplay login 重新登入。` | `commands/play.rs` | 1 行 |

- `docs/usage.md` 仍有 `netflix.com` 與 `NetflixId`。它們是登入步驟的網址、cookie 名稱與程式的英文輸出，不是畫面訊息。
- 這個修正處理了 `docs/qa/B3.md` 的觀察（真實帳號播放連線失敗的錯誤訊息含服務名稱）。

## 真實帳號

- 16:23:42 在 G7-PLAY 租約內，經 `tools/nflease.py run --`。主 tree main `e4261ef`，片名 81205851，`NFVIEW_INJECT_NET_ERR=0:60:msl`。
- 結果：PASS。MSL 連線在取 license 之前失敗，`license ok` 0 次，結束碼 1。

```
[netinject] network errors from 0.0 s for 60.0 s, scope msl
site ok; MSL handshake...
[play] handshake request failed: injected network error (msl)
Error: 無法建立播放連線。請檢查網路後重新播放。
```

- log 中含中文又含服務名稱的行：0 行。
- 這個錯誤在開視窗之前發生，訊息印在終端機，沒有播放畫面。

## v0.3.0-rc.1 重測

- **版本：** v0.3.0-rc.1（`fff5da5`）
- **執行檔：** `~/.local/bin/nfview-rc` 與 `~/.local/bin/nfplay-rc`（`/home/foxdie/.local/opt/nfplay/v0.3.0-rc.1/`）
- **執行環境：** `RC-v0.3.0` 租約內（22:49:07～23:45:47），經 `tools/nflease.py run --` 與主 tree 的 `tools/headless.sh`。
- **日期：** 2026-12-14 23:34:49～23:34:52（bt，0 次 license）
- **結論：** PASS。

| 項目 | 結果 | 證據 |
|---|---|---|
| 真實帳號的失敗訊息 | PASS | `NFVIEW_INJECT_NET_ERR=0:60:msl`：`Error: 無法建立播放連線。請檢查網路後重新播放。`，結束碼 1 |
| 含中文又含服務名稱的行 | PASS | 0 行（`brand_in_han_lines=0`） |
| 其他訊息 | PASS | E123 的訊息（fe、fe2）與網路中斷的訊息（r5）沒有服務名稱 |

原始資料：`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/nf30/` 與 `/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/nf30.log`（本機，沒有 commit）。租約紀錄見 `handoff/RC-v0.3.0-qa.md`。

原始資料：`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/rc030/`（本機，沒有 commit）。腳本是上一層的 `rc030.sh` 與 `r30-*.sh`。
