# 測試報告：DEF-PLAY-BACK

- **Issue／PR：** issue #137，PR #140（head `b7cd7c9`）
- **Review：** PASS（PR #140 留言）
- **合併 commit：** `179df31`（`tools/issue.py merge 140`，父 commit `a830d63`）
- **版號線：** v0.4.0。v0.3.1 hotfix 只 pick 程式 commit `b7cd7c9`（`src/browse.rs`、`src/ui.rs`），不 pick `37daf92`（`docs/usage.md`）
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-15

## 改動檔案（合併 commit 相對 main）

```
 docs/usage.md |  2 ++
 src/browse.rs | 46 ++++++++++++++++++++++++++++++++++++++++++++++
 src/ui.rs     | 58 ++++++++++++++++++++++++++++++++++++++++++++++++++++++----
 3 files changed, 102 insertions(+), 4 deletions(-)
```

browse 中播放時，播放畫面左上角有「返回」按鈕。`NFVIEW_UI_SCRIPT` 加 `tap=<x>,<y>` 動作。

## 檢查程序

1. `nfperf.lock` 有量測在用。合併經 `tools/lowload.sh --max 99` 取得鎖後才執行，避免 build 影響量測（等待 3805 s）。
2. 執行 `tools/issue.py merge 140`。
3. 實測用 `../wt/platform-merge` 的 `omniplay`。它和 `179df31` 的差異只有 `tasks/backlog.md`。
4. 實測用暫時的 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME`，經主 tree 的 `tools/headless.sh`，`NFVIEW_UI_LAYOUT=1`。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 284 passed，1 ignored，0 failed（合併前 283） |
| clippy | `cargo clippy --release --locked --all-targets -- -D warnings`（platform-merge） | exit 0 |
| 合併與 push | `tools/issue.py merge 140` | `MERGED PR #140 (DEF-PLAY-BACK) as 179df31; pushed main` |
| 按鈕座標 | `browse --fake tests/fixtures/browse`，進入播放 | `[ui] layout` 有 `back=16,16..192,56` |
| 視窗模式按按鈕 | 腳本 `2:key=enter;4:key=enter;15:tap=104,36;20:key=escape;23:key=q` | exit 0。依序 `back via=button`、`play end id=95034000 via=button license released release_ms=4`、`page=details back from play`、`page=home back`、`quit via=Q` |
| 全螢幕按按鈕 | 腳本 `2:key=enter;4:key=enter;10:key=f;16:tap=104,36;21:key=escape;24:key=q` | exit 0。`fullscreen=true via=F` 之後 `back via=button`、`license released release_ms=4`、`page=details back from play`、`page=home back` |
| 非嵌入不畫按鈕 | `omniplay test-play 5` | exit 0。`[ui] layout` 沒有 `back=`。`dropped=0 (0.00%)` |

- 全螢幕按按鈕時，log 沒有 `fullscreen=false` 行。lead 已接受（issue #137：`close` 送出離開全螢幕後播放器立刻結束）。

## 沒有驗證的項目

- 按鈕畫面的截圖（文字、中性圖示、沒有品牌色）：以 PR #140 內文為準，交 qa 看實際畫面。
- `tools/regress.sh`：以 PR #140 內文為準。
- v0.3.0 上 `cherry-pick -n b7cd7c9`：以 PR #140 內文為準（266 passed）。platform 在開 `hotfix/v0.3.1` 時 pick。

## 交給 qa

- 照 REQ-BRW-024 與 issue #137 的驗收條件。
- v0.3.1 hotfix 照 `docs/workflow/release.md` 第 6 節：qa 判 Done 後，platform 開 `hotfix/v0.3.1` 並 pick `b7cd7c9`。
