# 測試報告：UX-CONTEXT-MENU-PLAYER

- **Issue／PR：** issue #371，PR #374（head `6fa9c954`，F1 修正後 review）
- **Review：** PASS（PR #374 的 review，head `6fa9c954`）
- **合併 commit：** `a17a5b2b`（`tools/issue.py merge 374`）
- **版號線：** v0.7.0（`docs/releases/next.md` 的 0.7.0 目標任務）
- **日期：** 2026-12-21

## 改動檔案（合併 commit 相對 main）

```
 docs/design/UX-CONTEXT-MENU-PLAYER.md | 101 ++++++++++++++++++++++++++
 docs/usage.md                         |  22 ++++--
 src/browse.rs                         |  28 ++++++++
 src/player_bar.rs                     |  98 +++++++++++++++++++++-----
 src/ui.rs                             | 129 +++++++++++++++++++++++++++++++---
```

- 播放畫面的右鍵選單（REQ-UX-076），共用 `src/context_menu.rs`。
- 項目：暫停或播放、音軌與字幕、全螢幕或離開全螢幕、返回。
- 選單開著時，控制列與游標不隱藏。
- 開始播放的載入畫面不開選單（review F1）。

## 檢查程序

1. 第 1 次執行 `tools/issue.py merge 374` 時，工具擋下：head `6976744d` 和 review 的 head `0501d6b9` 不同。platform 沒有用 `--force`，在 issue #371 留言。
2. F1 修正後，最新 review 的 head 是 `6fa9c954`，和 PR 的 head 相同。分支的基底是新歷史（`c895a66` 是它的祖先）。`git merge-tree` 對 main 沒有衝突。
3. 確認任務在 `docs/releases/next.md` 的 0.7.0 目標任務。
4. 確認 PR 的 Actions（`linux`、`windows`）都通過。
5. 合併前確認 `git log origin/main..main` 的作者都是 `wusung`。
6. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 374`。
7. 從 `../wt/platform-merge` 複製執行檔。它的 `src`、`tests`、`Cargo.*` 和合併 commit 相同。
8. 用新執行檔執行 `test-play 40` 1 次，播 Sintel。
   - 指令加主 tree 的 `tools/headless.sh`，設 `NFVIEW_UI_LAYOUT=1`。
   - 用暫時的 `HOME` 與 4 個 XDG 變數。
   - 視窗 1280×720，控制列是 `bar=0,606..1280,720`，播放鍵在 (42,668)。
9. 用新執行檔執行 `browse --fake tests/fixtures/browse --fake-delay-ms 0` 2 次：選片視窗內播放，與開始播放的載入畫面。
10. 用 `tools/regress.sh` 比較新執行檔與前次結果（UX-TRAILER-BTN 合併後）。

只用公開測試內容與假資料。platform 沒有送 Netflix 或 Disney+ 的請求。

## 結果

第 8 步（`test-play 40`）：

| 時間 | 腳本 | log（摘要） |
|---|---|---|
| 3.0 | `rtap=400,200` | `context open at=player items=pause,tracks,fullscreen,back`，`menu=400,200,188,152` |
| 5.0 | `key=escape` | `close reason=esc` |
| 6.0 | `rtap=600,660`（控制列） | 沒有 `context open` |
| 7.0～7.8 | `rtap`，`↓`，`Enter` | `pick=pause`，`pause via=context pos=6.366s` |
| 9.0～9.9 | `rtap`，`↓`，`Enter` | 截圖的第 1 項是「播放」。`play via=context` |
| 11.0～11.8 | `rtap`，`↓` 2 次，`Enter` | `pick=tracks`，`menu panel open focus=Subs` |
| 15.0、15.1 | `rtap=400,200`，`rtap=1000,100` | `close reason=reopen`，再 `context open`。沒有 `fullscreen=` 行 |
| 16.0 | `tap=800,100` | `close reason=outside` |
| 17.0 | `rtap=1275,600` | `menu=1087,448,188,152`，往左、往上開，在視窗內 |
| 18.0 | `tap=42,668`（播放鍵） | `close reason=outside`，沒有 `pause via=button` |
| 19.0、19.5 | `rtap`，`window-focus=off` | `close reason=focus` |
| 21.0～21.8 | `rtap`，`↓` 3 次，`Enter` | `pick=fullscreen`，`fullscreen=true via=context latency=14.6ms` |
| 23.0～29.6 | `rtap`，停 6 秒，`↓` 3 次，`Enter` | `menu=400,200,188,152 window=1920,1080`。截圖的第 3 項是「離開全螢幕」，有控制列。`fullscreen=false via=context` |
| 31.0～32.0 | `rtap`，`↓` 4 次，`Enter` | `pick=back`，`quit via=context` |

- 第 3～5 秒選單開著，沒有暫停。第 7.8 秒暫停時 `pos=6.366s`，播放有持續。
- 全螢幕時選單在第 23.0～29.6 秒開著，這段沒有 `bar hidden`。第 29.601 秒選單關閉後才有 `bar hidden (idle 6552ms)`。
- 第 3.001 秒的 `bar hidden (idle 3001ms)` 和 `rtap` 在同一個時間，出現在 `context open` 之前。

第 9 步：

| 情形 | log（摘要） |
|---|---|
| 選片視窗內播放 | `rtap=400,200` 開選單。`tap=42,668`（播放鍵）：`close reason=outside`，沒有 `pause via=button`。選 `pause`：`pause via=context`。選 `back`：`back via=context`，`play end ... via=context license released` |
| 開始播放的載入畫面（`start-delay=5`） | `loading show kind=play` 之後，`rtap=400,200` 與 `rtap=640,360` 都沒有 `context open`。`Esc`：`play cancel`，`loading hide reason=cancel` |

| 驗收條件 | 指令或步驟 | 結果 |
|---|---|---|
| REQ-UX-076 (1) | 第 8 步 3.0 秒 | 項目正確，播放持續 |
| REQ-UX-076 (2) | 第 8 步 6.0 秒 | 控制列上不開 |
| REQ-UX-076 (3) | 第 8 步 7.0～9.9 秒 | 暫停與播放各切換 1 次，文字跟著變 |
| REQ-UX-076 (4) | 第 8 步 11.0 秒 | 音軌與字幕面板開啟 |
| REQ-UX-076 (5) | 第 8 步 21.0～29.6 秒 | 進入全螢幕 14.6 ms。全螢幕時項目是「離開全螢幕」，選它回到視窗 |
| REQ-UX-076 (6) | 第 8、9 步 | 獨立視窗是 `quit via=context`。選片視窗內是 `back via=context`，license 已釋放 |
| REQ-UX-076 (7) | 第 8 步 15.0、23.0 秒 | 連按 2 次右鍵沒有切換全螢幕。全螢幕時選單開 6.6 秒，控制列沒有隱藏 |
| 2. 共通規則 | 第 8、9 步 | 視窗與全螢幕的選單都在視窗內。`esc`、`outside`、`focus` 都關閉。點選單外的播放鍵沒有暫停 |
| 3. 第 6 點與 BROWSE 的測試 | `tools/issue.py merge 374` | 都通過 |
| 4. build、test、clippy | 同上（platform-merge） | 都通過。passed 981，failed 0，ignored 4（前次 978）。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-374.log` |
| 4. PR 的 Actions | `gh pr checks 374` | `linux` pass（2m46s），`windows` pass（1m48s） |
| 4. regress | 第 10 步 | `summary pass=16 diff=0`，`load_max` 是 9.31，`lowload=1` |
| 合併與 push | 同條件 4 | `MERGED PR #374 (UX-CONTEXT-MENU-PLAYER) as a17a5b2b; pushed main`。作者都是 `wusung` |
| 執行檔大小 | `stat` | 前次 31594776 bytes，改後 31579368 bytes |

## 其他

- design-189 的 worktree 已刪除（分支保留）。它的 scratchpad 有 1.6G 的 `target/`，已刪除。
