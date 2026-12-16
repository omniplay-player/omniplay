# 測試報告：DEF-RELOGIN-Q

- **Issue／PR：** issue #274，PR #275（head `034366c`）
- **Review：** PASS（issue #274 lead 留言）
- **合併 commit：** `a58946d`（`tools/issue.py merge 275`）
- **版號線：** v0.5.0
- **日期：** 2026-12-17

## 改動檔案（合併 commit 相對 main）

```
 docs/usage.md |  2 ++
 src/browse.rs | 58 +++++++++++++++++++++++++++++++++++++++++++++++++++++++++-
```

重新登入畫面開著時，按 `Q` 結束程式。`Esc` 只關閉畫面。

## 檢查程序

1. 合併前確認 PR head 是 `034366c`。`git merge-tree` 對 main 沒有衝突。
2. 合併經 `tools/lowload.sh --max 99 --hold 1` 取得 `nfperf.lock` 後執行，再執行 `tools/issue.py merge 275`。
3. 從 `../wt/platform-merge` 複製執行檔。它的 `src` 和合併 commit 相同。
4. 用主 tree 的 `tools/headless.sh` 執行 `browse --fake tests/fixtures/browse`。暫時的 `HOME` 與 `XDG_*`，`OMNIPLAY_NO_AUDIO=1`。用 `NFVIEW_FAKE_AUTH_EXPIRED` 讓 1 個服務的登入過期。
5. 前次執行檔（UX-NAV-BAR2 合併後）與新執行檔跑同一個腳本，比較結果。
6. 用 `tools/regress.sh` 比較新執行檔與前次結果。

## 結果

| 項目 | 腳本的步驟 | 結果 |
|---|---|---|
| build、test、clippy | `tools/issue.py merge 275`（platform-merge） | 都通過。lib 710 passed，4 ignored，0 failed（前次 707）。`omniplay` 執行檔 23 passed。log `docs/test-reports/.merge-PR-275.log` |
| 合併與 push | 同上 | `MERGED PR #275 (DEF-RELOGIN-Q) as a58946d; pushed main` |
| Netflix 過期，按 `Q` | `2:key=l;3:key=q;6:key=escape;7:key=q` | 前次：t=3 的 `Q` 沒有作用，t=7.001 按 `Esc` 之後才結束。改後：`t=3.000 quit via=Q relogin=netflix`，結束碼 0 |
| Disney+ 過期，按 `Q` | `1:key=enter;2:key=l;3:key=q;6:key=escape;7:key=q` | 前次：`t=6.000 relogin cancel`，`t=7.000 quit via=Q`。改後：`t=2.000 relogin open service=disney`，`t=3.013 quit via=Q relogin=disney` |
| `Esc` 只關閉畫面 | `2:key=l;3:key=escape;5:key=q`（Netflix） | `t=3.000 relogin cancel service=netflix`，程式沒有結束。`t=5.000 quit via=Q` |
| regress | `tools/regress.sh --bin <新> --base <前次>` | `summary pass=16 diff=0`。`load_max` 是 12.86 |
| 執行檔大小 | `ls -l` | 前次 30721152 bytes，改後 30721736 bytes，多 584 bytes |

- Disney+ 的腳本要先按 `enter`。Netflix 的設定檔選單在 t=0.5 開啟，選單開著時 `L` 不開重新登入畫面。PR #275 的執行環境沒有這個選單。

## 沒有驗證的項目

- 取消按鈕（`tap=618,466`）：只看 PR #275 的結果。
- 真實服務的登入過期：由 qa 用真實帳號實測。
