# qa 報告：DEF-X11-FS-POS

- **Issue／PR：** issue #4，PR #6（合併 commit `6a3374e`）
- **版本：** main `6d5aac4`（含 `6a3374e`）
- **日期：** 2026-12-14
- **執行環境：** 主 tree 的 `tools/headless.sh`。X11 用 `NF_HEADLESS_X11=1`。聲音送 `nfnull`。輸入只用 `NFVIEW_UI_SCRIPT`。
- **結論：** PASS（驗收條件 1～4 全部通過）。另有 1 項觀察，見「觀察」。

## 結果

| 條件 | 結果 | 證據 |
|---|---|---|
| 1 X11：5 次離開全螢幕都回到原位置，尺寸相同 | PASS | 5 次都是 `restore position via=x11 saved=320,194 now=320,222 request=320,166`，接著 `geometry fs=false size=1280x720 inner=1280x720+320+194`。位置差 0 px。結束碼 0 |
| 2 Wayland：尺寸還原，行為和改前相同，沒有多出的位置命令 | PASS | `restore position` 0 行。5 次 `geometry fs=false size=1280x720`。`fullscreen=` 行去掉時間後，和改前 `e9c096b` 完全相同。結束碼 0 |
| 3 回歸 `test-play 30` | PASS | 見下表 |
| 4 `cargo test`、clippy | PASS | `test result: ok. 78 passed; 0 failed`。`cargo clippy --lib --bin nfview`：`src/ui.rs` 0 個警告 |
| core dump | 沒有 | 測試前 0，測試後 0 |

### 條件 3

| 執行 | 結束碼 | 丟棄 | sync p95 | nonmono |
|---|---|---|---|---|
| Wayland `test-play 30` | 0 | 0 (0.00%) | 1.1 ms | 0 |
| X11 `test-play 30` | 0 | 0 (0.00%) | 1.3 ms | 0 |
| X11 `test-play 40`（條件 1） | 0 | 0 (0.00%) | 3.4 ms | 0 |
| Wayland `test-play 40`（條件 2） | 0 | 1 (0.10%) | 4.7 ms | 0 |

### 改前對照（`e9c096b`，同一個腳本）

- X11：改前沒有 `restore position` 與 `geometry` log。G5 qa 已記錄改前每次離開下移 28 px。
- Wayland：`fullscreen=` 行和改後相同。

## 快速切換（lead review 重點 5）

腳本：`3:f;3.1:esc;3.2:f;6:esc;8:f;8.05:esc;8.1:f;8.15:esc;11:f;13:esc;13.3:f;15:esc`，`test-play 20`。

| 後端 | 結束碼 | panic | 丟棄 |
|---|---|---|---|
| X11 | 0 | 0 | 0 (0.00%) |
| Wayland | 0 | 0 | 0 (0.00%) |

## 觀察：N1 的偏移在多次快速切換後會累積

review 備註 N1 說，離開全螢幕後 0.3 秒內又按 F，會偏 28 px 一次，不累積。實測同一次執行中，每發生一次 N1，基準就下移 28 px，之後的還原以新基準為準：

```
t=6.287  restore position via=x11 saved=320,222 now=320,250 request=320,194
t=8.454  restore position via=x11 saved=320,250 now=320,278 request=320,222
t=13.287 restore position via=x11 saved=320,250 now=320,278 request=320,222
t=15.287 restore position via=x11 saved=320,250 now=320,278 request=320,222
```

- 起始位置是 Y 194（條件 1 的 `saved=320,194`）。第 1 段快速切換後，基準變 222。第 2 段後變 250。
- 一般操作（兩次切換間隔大於 0.3 秒）不會發生，第 3、4 次還原都回到 250，沒有再下移。
- 只在 X11 發生。不影響驗收條件。是否處理由 lead 決定。

## 原始資料

`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/x11.log` 與同目錄的 `x11/`（本機，沒有 commit）。

## v0.2.0-rc.2 重測

- **版本：** v0.2.0-rc.3（`0eea37a`）。沿用 v0.2.0-rc.2 的結果，rc.3 的差異只有 nfplay。下表的結果是 v0.2.0-rc.2（`e66788a`）的執行檔測得（pm 決定，`handoff/KICKOFF-pm.md`）
- **執行檔：** `~/.local/bin/nfview-rc`（`/home/foxdie/.local/opt/nfplay/v0.2.0-rc.2/nfview`）
- **日期：** 2026-12-14 17:44～17:46
- **執行環境：** 主 tree 的 `tools/headless.sh`，聲音送 `nfnull`。X11 用 `NF_HEADLESS_X11=1`。
- **結論：** PASS（條件 1～3）。

| 項目 | 結果 | 證據 |
|---|---|---|
| 1 X11 位置還原 | PASS | 慢速切換 5 次，都是 `restore position via=x11 saved=320,194`，接著 `inner=1280x720+320+194`。位置差 0 px |
| 2 Wayland | PASS | `restore position` 0 行，`geometry fs=false size=1280x720`，rc=0，沒有 panic |
| 3 回歸 | PASS | `dropped=0 (0.00%)`，`nonmono=0` |

- 條件 4 的 `cargo test` 是原始碼項目。主 tree `1d35ffc`：`260 passed; 0 failed; 1 ignored`。

原始資料：`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/rc022/`（本機，沒有 commit）。
