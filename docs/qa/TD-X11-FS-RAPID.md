# qa 報告：TD-X11-FS-RAPID

- **Issue／PR：** issue #8，PR #10（合併 commit `2ad2c21`）
- **版本：** main `d9a218b`（含 `2ad2c21`）
- **日期：** 2026-12-14
- **執行環境：** 主 tree 的 `tools/headless.sh`。X11 用 `NF_HEADLESS_X11=1`。聲音送 `nfnull`。輸入只用 `NFVIEW_UI_SCRIPT`。測試期間 load average 34→24（其他 agent 在 build）。
- **結論：** PASS（驗收條件 1～3 全部通過）。另有 2 項觀察。

## 腳本

每段是 F、0.2 秒後 Esc、0.1 秒後 F、2 秒後 Esc，共 3 段：

```
3:key=f;3.2:key=escape;3.3:key=f;5.3:key=escape;8:key=f;8.2:key=escape;8.3:key=f;10.3:key=escape;13:key=f;13.2:key=escape;13.3:key=f;15.3:key=escape
```

## 結果

| 條件 | 結果 | 證據 |
|---|---|---|
| 1 X11：最後離開後位置和第一次進入前相同（±2 px） | PASS | 跑 3 次。第一次進入前都是 `+320+194`（`saved=320,194`），最後離開後都是 `inner=1280x720+320+194`。差 0 px。結束碼 0，沒有 panic |
| 2 Wayland：行為不變，不送位置命令 | PASS | `restore position` 0 行。6 次 `geometry fs=false size=1280x720`。結束碼 0，`dropped=0 (0.00%)` |
| 3 `cargo test` | PASS | `test result: ok. 88 passed; 0 failed` |
| 回歸：X11 慢速 F／Esc 5 個來回 | PASS | 5 次都 `restore position ... saved=320,194 now=320,222`，之後 `+320+194`。`dropped=0 (0.00%)` |
| core dump | 沒有 | 測試前 0，測試後 0 |

### 每段的還原

X11 第 1 次執行。每段的第 2 次 Esc 後，位置在 Y 250（下移 2 個標題列），修正後回到 194：

```
t=5.701  restore position via=x11 saved=320,194 now=320,250 request=320,166
t=10.609 restore position via=x11 saved=320,194 now=320,250 request=320,166
t=15.607 restore position via=x11 saved=320,194 now=320,250 request=320,166
```

DEF-X11-FS-POS 的 qa（改前）同樣的情況，基準會下移成 222、250。這版 `saved` 一直是 194，不再累積。

### 丟棄

| 執行 | 丟棄 | nonmono |
|---|---|---|
| X11 第 1 次 | 5 (1.04%) | 0 |
| X11 第 2 次 | 1 (0.21%) | 0 |
| X11 第 3 次 | 7 (1.46%) | 0 |
| Wayland | 0 (0.00%) | 0 |
| X11 慢速 | 0 (0.00%) | 0 |

## 觀察

1. **丟棄率：** platform 報告 X11 快速切換 `dropped=35 (11.67%)`，主執行緒停約 0.7 秒。qa 3 次是 0.21%～1.46%，沒有 0.7 秒的停頓（F 的最大延遲 54.7 ms）。丟棄率不在驗收條件內。
2. **同一個 pass 的第 2 個按鍵沒有作用：** X11 第 3 次執行的第 3 段，主執行緒在 13.047～13.354 停了約 0.3 秒。13.2 的 Esc 與 13.3 的 F 在同一個 pass 送出：

   ```
   t=13.354 script key=escape
   t=13.354 script key=f
   t=13.388 fullscreen=false via=Esc latency=33.9ms
   ```

   Esc 生效，F 沒有作用，15.3 的 Esc 也就沒有作用。最後位置仍回到 194。只在負載高、主執行緒停頓時發生。不影響驗收條件。是否處理由 lead 決定。

## 原始資料

`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/rapid.log` 與同目錄的 `rapid/`（本機，沒有 commit）。

## v0.2.0-rc.2 重測

- **版本：** v0.2.0-rc.3（`0eea37a`）。沿用 v0.2.0-rc.2 的結果，rc.3 的差異只有 nfplay。下表的結果是 v0.2.0-rc.2（`e66788a`）的執行檔測得（pm 決定，`handoff/KICKOFF-pm.md`）
- **執行檔：** `~/.local/bin/nfview-rc`（`/home/foxdie/.local/opt/nfplay/v0.2.0-rc.2/nfview`）
- **日期：** 2026-12-14 17:44～17:46
- **執行環境：** 主 tree 的 `tools/headless.sh`，聲音送 `nfnull`。X11 用 `NF_HEADLESS_X11=1`。
- **結論：** PASS（條件 1、2）。

| 項目 | 結果 | 證據 |
|---|---|---|
| 1 X11 快速切換 | PASS | 第一次進入前 `saved=320,194`，最後離開後 `inner=1280x720+320+194`。差 0 px。rc=0，`panic=0` |
| 2 Wayland | PASS | `restore position` 0 行。`geometry fs=false size=1280x720`。rc=0，`dropped=0 (0.00%)` |

- 條件 3 的 `cargo test` 是原始碼項目。主 tree `1d35ffc`：`260 passed; 0 failed; 1 ignored`。

原始資料：`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/rc022/`（本機，沒有 commit）。
