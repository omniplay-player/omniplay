# qa 報告：DOC-USAGE-NEXT

- **Issue／PR：** issue #253，PR #254（合併 commit `e0dbc1f`）
- **說明：** 文件任務。pm 依 platform 的測試報告（`docs/test-reports/DOC-USAGE-NEXT.md`）判定 Done，main 驗收時沒有 qa 報告。本檔只記錄 rc 的比對。

## v0.4.0-rc.1 重測

- **版本：** v0.4.0-rc.1（`526e24b`）
- **執行檔：** `~/.local/bin/omniplay-rc`（`/home/foxdie/.local/opt/omniplay/v0.4.0-rc.1/omniplay`，sha256 開頭 `7948add908d8798e`）
- **判定：** PASS（不用帳號的範圍）
- **日期：** 2026-12-17 00:37～00:39
- **執行環境：** 文件任務。只比對文件與跑 `sttc_lint`，沒有執行播放器。

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| `docs/usage.md` 和合併 commit 相同 | PASS | `git diff e0dbc1f 526e24b -- docs/usage.md \| wc -l`：0。`e0dbc1f..526e24b` 沒有改這個檔的 commit |
| 4.5 節（選集與下一集）和合併 commit 相同 | PASS | 2 版的 4.5 節都在第 462 行，各 24 行。`diff` 的結果：相同 |
| 4.5 節的換集說明 | PASS | 合併 commit 改了 4.5 節的 3 處，`526e24b` 都保留：沒有片尾位置時，播完後播放下一集。換集時視窗與全螢幕狀態不變，不回到詳細頁。按「觀看片尾」，播完後畫面停在最後一格。合併的改動是 7 行新增、4 行刪除（`git diff 02c00a9 e0dbc1f`） |
| `sttc_lint` | PASS | `526e24b` 的 4.5 節：`0 finding(s)`。`526e24b` 的整個 `docs/usage.md`：`0 finding(s)`（platform 的合併時也是 0 筆） |

### 沒有重測的項目

- 說明和實際畫面是否一致：platform 的報告也沒有驗證。換集的實際行為在 DEF-UX-NEXT-TRANSITION 的 qa 報告驗收。
