# qa 報告：G7-RETRY

- **Issue：** issue #42（合併 `c3a9470`）
- **版本：** main `e4dfafc`
- **日期：** 2026-12-14
- **執行環境：** 主 tree 的 `tools/headless.sh`。E123 用 `NFVIEW_FAKE_E123` 注入，只影響測試內容。不送請求到 Netflix。
- **結論：** 驗收條件 2～5 PASS。REQ-PLAY-085 的 Netflix 實測（使用者用網頁版占名額）還沒做，等 lead 安排。
- **重試次數：** 用 `[play] retry after E123 (attempt n)` 計算（lead 留言）。

## 結果

| 條件 | 結果 | 證據 |
|---|---|---|
| 2 play 模式：E123 → Enter → 播放 → `q` | PASS | 見「play 模式」r1。結束碼 0 |
| 2 browse 嵌入：詳細頁 → E123 → 重試 → 播放 → `Esc` | PASS | 見「browse 模式」。回到同一個詳細頁，結束碼 0 |
| 2 E123 畫面按 `Esc` | PASS | r2：`quit via=Esc`、`engine finished via=exit`，結束碼 1，訊息和以前相同 |
| 2 重試中取消 | PASS | r3：`retry via=Enter`、`engine finished via=retry`、`retry cancel via=Esc`、`engine finished via=cancel`。結束碼 1，沒有 panic |
| 2 10 s 內不重送 | PASS | r4：3.0 s 按 Enter `armed: runs in 6.2s`，4.0 s 再按 `armed: runs in 5.2s`。9.195 s 才重試，只有 1 行 `attempt 2` |
| 2 連續 2 次 E123 | PASS | r4（`NFVIEW_FAKE_E123=2`）：`attempt 2` 後第 2 次 E123，16.0 s 按 Enter，19.196 s `attempt 3`，之後播放，`q` 結束，結束碼 0 |
| 3 其他錯誤沒有「重試」 | PASS | r5（`NFVIEW_INJECT_NET_ERR=5:60`）：`network error shown: 網路中斷，按播放鍵重試`。14 s 按 Enter、16 s 按 Esc，都沒有 retry 行。`Q` 結束，結束碼 0 |
| 4 B3-PLAY 回歸 | PASS | browse 播放後 `Esc` 回詳細頁，見「browse 模式」。`test-play 30`：結束碼 0，`dropped=0 (0.00%)`，`p95|err|=3.3ms`，`nonmono=0` |
| 5 `cargo test`、clippy | PASS | `230 passed; 0 failed; 1 ignored`，含 `browse::tests::retry_finishes_old_engine_before_new_start`、`retry_cancel_leaks_nothing`、`ui::tests::retry_gate_waits_ten_seconds`。clippy 警告不含 `ui.rs`、`browse.rs`、`commands/play.rs` |

## play 模式（r1）

```
[testcontent] license request 1: fake E123 (NFVIEW_FAKE_E123), no request sent
[ui] t=3.000 retry via=Enter armed: runs in 5.5s (10 s gap)
[ui] t=8.530 retry via=countdown
[play] retry after E123 (attempt 2)
[play] engine finished via=retry report_ms=0 release_ms=16
[play] playing after retry (attempt 2) start_ms=632
[ui] t=25.002 quit via=Q
[play] engine finished via=exit report_ms=0 release_ms=33
```

## browse 模式

```
[browse] t=4.554 playing id=95034000 title=81034 start_ms=554 attempt=1
[testcontent] license request 1: fake E123 (NFVIEW_FAKE_E123), no request sent
[ui] t=3.444 retry via=Enter armed: runs in 6.0s (10 s gap)
[ui] t=9.444 retry via=countdown
[play] retry after E123 (attempt 2)
[browse] t=14.000 play retry id=95034000 attempt=2
[browse] t=14.002 play end id=95034000 via=retry license released report_ms=0 release_ms=1
[browse] t=14.513 playing id=95034000 title=81034 start_ms=512 attempt=2
[browse] t=25.033 play end id=95034000 via=Esc license released report_ms=1 release_ms=31
[browse] t=25.034 page=details back from play id=81034 season=0 episode=0
[browse] t=25.535 page=details ready ms=501 id=81034
```

- 5 個執行共 5 行 `retry after E123 (attempt`，和按下的重試次數相同。

## lead 決定 52：用測試內容驗收 REQ-PLAY-080、085

- 決定 52：E123 改用 `NFVIEW_FAKE_E123` 在測試內容驗收，真實帳號選做。
- 14:3x 用 main `652374e`（執行檔 14:23:20 build）重跑 2 次，`play --fake`，`NFVIEW_FAKE_E123=1`。

| REQ | 結果 | 證據 |
|---|---|---|
| REQ-PLAY-080（main） | PASS | 顯示 `同時播放的名額已滿（E123），無法播放。請停止其他裝置上的播放，等 2 分鐘後再重新播放。`。第 8 秒按 Esc，`engine finished via=exit`，結束碼 1。沒有取得 license（`no request sent`） |
| REQ-PLAY-085（main） | PASS | 第 12 秒按 Enter：`retry after E123 (attempt 2)`，`playing after retry (attempt 2) start_ms=641`，2.45 s 後時鐘開始（10 秒內）。第 30 秒按 q，結束碼 0 |

- REQ-PLAY-080 的 v0.2.0-rc.1：rc 不含 G7-RETRY（`c3a9470` 不在 `v0.2.0-rc.1` 之前），執行檔沒有 `NFVIEW_FAKE_E123`。所以 rc 無法用測試內容驗收 080，只能用真實帳號（選做）。
- 訊息的「等 2 分鐘後再重新播放」和重試按鈕並存。按鈕在 10 秒後就可以重試。是否要改訊息，請 pm 判定。

## 原始資料

`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/bset.log` 與同目錄的 `bset/`（本機，沒有 commit）。

## v0.3.0-rc.1 重測

- **版本：** v0.3.0-rc.1（`fff5da5`）
- **執行檔：** `~/.local/bin/nfview-rc` 與 `~/.local/bin/nfplay-rc`（`/home/foxdie/.local/opt/nfplay/v0.3.0-rc.1/`）
- **執行環境：** 主 tree 的 `tools/headless.sh`，聲音送 `nfnull`。只用公開測試內容與假資料。 用 `NFVIEW_FAKE_E123` 與 `NFVIEW_INJECT_NET_ERR`。
- **日期：** 2026-12-14 22:58～23:00、23:06～23:08
- **結論：** PASS（條件 2～4）。條件 5 是原始碼項目，rc build log 的 `cargo test` 是 lib 265 passed。真實的 E123 要使用者在其他裝置占住名額，這次沒有做（`handoff/RC-v0.3.0-qa.md`）。

| 項目 | 結果 | 證據 |
|---|---|---|
| 2 play：E123 → Enter → 播放 → `q` | PASS | r1：`retry after E123 (attempt 2)`、`playing after retry (attempt 2)`，結束碼 0 |
| 2 E123 畫面按 `Esc` | PASS | r2：`quit via=Esc`，結束碼 1 |
| 2 重試中取消 | PASS | r3：`engine finished via=retry`，之後 `quit via=Esc`、`engine finished via=cancel`，結束碼 1 |
| 2 10 s 內不重送 | PASS | fe2 p：3.0 s 按 Enter，`armed: runs in 6.1s (10 s gap)`，9.112 s `retry via=countdown` |
| 2 連續 2 次 E123 | PASS | r4（`NFVIEW_FAKE_E123=2`）：`attempt 2`、`attempt 3` 都播放，結束碼 0 |
| 2 browse 嵌入 | PASS | rb：`play retry ... attempt=2`、`playing ... attempt=2`，`Esc` 後 `page=details back`，結束碼 0 |
| 3 其他錯誤沒有「重試」 | PASS | r5（`NFVIEW_INJECT_NET_ERR`）：`network error shown: 網路中斷，按播放鍵重試`，沒有 E123 的重試，結束碼 0 |
| 4 B3-PLAY 回歸 | PASS | 見 `docs/qa/B3-PLAY.md` |

原始資料：`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/rc030/`（本機，沒有 commit）。腳本是上一層的 `rc030.sh` 與 `r30-*.sh`。
