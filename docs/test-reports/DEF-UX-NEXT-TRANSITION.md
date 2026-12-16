# 測試報告：DEF-UX-NEXT-TRANSITION

- **Issue／PR：** issue #241，PR #245（head `bf16dcb`）
- **Review：** PASS（issue #241 lead 留言）
- **合併 commit：** `fcd15ac`（`tools/issue.py merge 245`）
- **版號線：** v0.4.0
- **日期：** 2026-12-16

## 改動檔案（PR）

- `src/browse.rs`（+382 −12）、`src/player_next.rs`（+46 −10）：換下一集時，畫面是黑底加集名的轉場畫面，不再畫詳細頁與選集清單。全螢幕與焦點保持不變。啟播失敗時有「重試」「返回」。log 加 `next transition start`、每格 `next transition frame=N details_draws=D list_draws=L`、`next transition end`、`failed`、`retry`、`back`。
- `NFVIEW_UI_SCRIPT` 加 2 個測試動作：`start-fail`、`start-delay=<秒>`。

## 檢查程序

1. 合併前確認 PR head 是 `bf16dcb`。
2. 合併經 `tools/lowload.sh --max 99 --hold 1` 取得 `nfperf.lock` 後執行（等待 2 s），再執行 `tools/issue.py merge 245`。
3. 實測用 platform-merge 的 `omniplay`（`f98e669`，和 `fcd15ac` 只差 `docs`、`tasks`、`handoff`）。
4. 用 swe-130 的 `cases.sh`、`run.sh`、`check.py` 重跑 11 種情況。只把 `run.sh` 的工作目錄從 worktree 改成主 tree。每次用暫時的 `HOME` 與 `XDG_*`，設定 `OMNIPLAY_NO_AUDIO=1`，加主 tree 的 `tools/headless.sh`。只用 `browse --fake tests/fixtures/browse`，只用按鍵與 `tap`。沒有送 Netflix 或 Disney+ 的請求。
5. `check.py` 對每次轉場檢查 3 項：
   - 每格的 `details_draws` 與 `list_draws`。
   - 舊集 `license released` 與新集 `license request` 的順序。
   - 開始與結束時的全螢幕與焦點。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 587 passed，4 ignored，0 failed（合併前 583）。`omniplay` 執行檔 19 passed（和合併前相同） |
| 新增的測試 | 同上 | `player_next::tests::next_at_the_end`、`browse::tests::next_label_and_season_retry`、`transit_fail_and_back`、`injected_start` 都是 ok |
| clippy | `cargo clippy --release --locked --all-targets -- -D warnings`（platform-merge） | exit 0 |
| 合併與 push | `tools/issue.py merge 245` | `MERGED PR #245 (DEF-UX-NEXT-TRANSITION) as fcd15ac; pushed main` |
| 11 種情況 | `cases.sh` | 11 個都 exit 0 |
| 敏感字串 | `rg 'hmac=\|psid=\|aid=\|did=\|eyJ\|Bearer'`（11 個 log） | 0 筆 |
| regress | `tools/regress.sh --base <DEF-POSTER-CACHE-PATH 的結果>` | `summary pass=16 diff=0`，exit 0 |

每次轉場（`check.py` 的輸出）：

| 情況 | 換集 | 記錄的格數，有頁面繪製的格數 | 全螢幕／焦點 | license 順序（released → request） | 開始到新集第 1 格 |
|---|---|---|---|---|---|
| 1 同季，倒數結束 | 89000101 → 89000102 | 11，0 | true/true，不變 | 37.317 → 37.810 | 1.193 s |
| 2 跨季，`N` | 89000104 → 89000201 | 28，0 | true/true，不變 | 18.011 → 19.069 | 1.669 s |
| 3 沒有片尾時間 | 95001000 → 95001001 | 11，0 | true/false，不變 | 28.446 → 28.970 | 1.148 s |
| 4 選集面板選第 3 集 | 89000101 → 89000103 | 22，0 | true/true，不變 | 18.010 → 18.629 | 1.238 s |
| 5a 慢啟播（`start-delay=5`） | 89000101 → 89000102 | 11，0 | true/true，不變 | 18.010 → 23.581 | 6.172 s |
| 5b 慢載入下一季（`--fake-delay-ms 5000`） | 89000104 → 89000201 | 11，0 | true/true，不變 | 45.007 → 50.595 | 6.186 s |
| 6 觀看片尾（`W`） | 沒有換集 | 沒有轉場 | — | — | `countdown cancelled via=W` |
| 7 啟播失敗後重試 | 89000101 → 89000102 | 24，0 | true/true，不變 | 18.009 → 22.531 | 5.106 s |
| 7b 啟播失敗後返回 | — | 6，0 | — | — | `next transition back via=Enter` |
| 8 轉場中按 `Esc` | — | 5，0 | — | — | `next transition back via=Esc` |
| 9 連播確認，第 1～3 次 | 89000101 → 102 → 103 → 104 | 3、5、5，0 | false/true，不變 | 3 次都是 released 在前 | 1.086、1.661、1.475 s |

- 每次轉場的 `end` 行都是 `details_draws=0 list_draws=0`。
- 5a、5b 扣掉注入的 5 秒後約 1.2 s。都在既有的 10 秒上限內。
- 截圖 `t3.png`（情況 2）：1920x1080 黑底，「接力測試影集　第 2 季第 1 集」與「準備播放下一集…　Esc：取消」。
- `load_max` 是 22.41（合併）與 9.78（regress），本機有不屬於本專案的負載。結果都通過門檻，依決定 79 採用。

## 沒有驗證的項目

- Netflix 真實影集的連續 2 集與跨季：由 qa 在使用者的試看結束後實測（lead 留言）。
- X11 的視窗位置還原（PR 的已知限制）：換集時不離開全螢幕，下一集離開全螢幕時不還原前一集的視窗位置。要改 `src/ui.rs`，由 lead 判斷。
- `docs/usage.md` 第 477、478 行和新的行為不同（PR 的已知限制），要另派文件修改。

## 交給 qa

- 照 issue #241 的驗收條件與 REQ-UX-035。
- 換集時應看到黑底加集名，不應看到詳細頁。log 有 `next transition` 的行。
