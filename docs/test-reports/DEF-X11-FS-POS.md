# 測試報告：DEF-X11-FS-POS

- **Issue／PR：** issue #4，PR #6（head `7b638dd`，swe-15）
- **Review：** PASS（PR #6 留言）
- **合併 commit：** `6a3374e`（`tools/issue.py merge 6`，父 commit `e9c096b`）
- **版號線：** v0.2.0 目標任務
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-14

## 改動檔案

```
src/ui.rs +102 -3
```

## 檢查程序

1. 確認主 tree 暫存區是空的，而且沒有進行中的合併。
2. 執行 `tools/issue.py merge 6`。工具在 `../wt/platform-merge` 合併 `origin/main`，執行 build 與 test。通過後，工具在主 tree 合併並 push。
3. 在主 tree 重新 build，再用主 tree 的 `tools/headless.sh` 跑驗收條件 1（X11）與 2（Wayland）。聲音送到 null sink `nfnull`。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0，14.25 秒 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 78 passed，0 failed |
| 合併與 push | `tools/issue.py merge 6` | `MERGED PR #6 (DEF-X11-FS-POS) as 6a3374e; pushed main`。PR 狀態 MERGED，issue #4 已關閉，label 改成 `role:qa,status:merged` |
| 驗收條件 1（X11） | `NF_HEADLESS_X11=1 NFVIEW_UI_SCRIPT=<F／Esc 5 個來回> tools/headless.sh ./target/release/nfview test-play 40` | exit 0 |
| 驗收條件 2（Wayland） | 同一個腳本，headless.sh 預設模式 | exit 0 |
| core dump | `coredumpctl list --since -10min` | 沒有新項目 |

build 與 test 的 log：`docs/test-reports/.merge-PR-6.log`（本機，沒有 commit）。

### 驗收條件 1（X11）

5 次離開全螢幕都印一行 `restore position via=x11 saved=320,194 now=320,222 request=320,166`。之後的 geometry 都是 `inner=1280x720+320+194`，回到全螢幕前的位置，不累積下移。最後一次：

```
[ui] t=21.033 geometry fs=false size=1280x720 inner=1280x720+320+222 outer=1280x720+320+222
[ui] t=21.312 restore position via=x11 saved=320,194 now=320,222 request=320,166
[ui] t=21.320 geometry fs=false size=1280x720 inner=1280x720+320+194 outer=1280x720+320+194
frames: shown=460 dropped=1 (0.22%) span=19.19s avg_fps=23.91
cdm: nonmono=0 decode_errors=0
```

第 4 次按 F（t=15.005）時，記錄的 `inner=1280x720+0+28` 是 WM 還沒完成移動時的中間值。下一行 geometry 已是全螢幕，結果不受影響。

### 驗收條件 2（Wayland）

- `restore position` 0 行，沒有多出的位置命令。
- 5 次 `geometry fs=false` 都是 `size=1280x720`，尺寸還原。

```
frames: shown=514 dropped=0 (0.00%) span=21.40s avg_fps=23.97
cdm: nonmono=0 decode_errors=0
```

## 交給 qa

- 依 issue #4 的驗收條件實測。X11 用 `NF_HEADLESS_X11=1` 加主 tree 的 `tools/headless.sh`。
- review 備註 N1：離開全螢幕後 250～320 ms 內又按 F，會偏 28 px 一次，不累積。N2：修正依賴 WM 用 NorthWest gravity。
