# qa 報告：TD-HOOK-RM-VAR

- **Issue：** #551（PR #553）
- **合併 commit：** `9c0f0c1b`。測試報告 `docs/test-reports/TD-HOOK-RM-VAR.md`。
- **測試對象：** 主 tree（main `09620026`，包含 `9c0f0c1b`）的 `tools/hooks/rm_guard.py` 與 `.claude/settings.json`。
- **日期：** 2026-12-24
- **判定：** PASS。另有 2 個小問題，不影響驗收（見「其他」）。

## 方式

- 執行 3 個測試檔：`python3 -I -B tools/hooks/test_rm_guard.py`、`test_display_guard.py`、`test_hooks_io.py`。
- 用 1 個 Python 程式把驗收條件的每個例子送進 `rm_guard.py`（stdin 是 hook 的 JSON），檢查輸出是 `deny` 還是放行。
- 在 qa 自己的工作階段實際送 1 個 `rm -f $S/<不存在的檔>`，確認 hook 有作用。

## 結果

| 驗收條件 | 結果 | 判定 |
|---|---|---|
| 1. 擋下 | 13 個例子都是 `deny`：`rm -rf $S/x`、`rm "$D"/a`、`rm ${T}/b`、`cd x && rm -f $S/y`、`rm a $S/b`、`sudo rm $X/a`、`command rm $X`、`/bin/rm $X`、`/usr/bin/rm -f $X`、`ls; rm $X`、`true \|\| rm $X`、`echo a \| rm $X`、`true && rm ${S}/z` | PASS |
| 2. 放行 | 10 個例子都沒有輸出：`rm "${S:?}"/x`、`rm -rf "${S:?}/x"`、`rm /tmp/abs/a`、`echo $S; rm /tmp/a`、`git commit -m "rm $X"`、heredoc 內的 `rm $X`、`rmdir $X`、`git rm $X`、`cargo rm x`、`npm rm x` | PASS |
| 3. 回覆的格式 | `hookSpecificOutput`、`hookEventName: PreToolUse`、`permissionDecision: deny`、`permissionDecisionReason`。理由 1 句，附改寫後的指令，例如 `rm -rf "${S:?}/x"` | PASS |
| 4. 解析失敗時放行 | 程式碼：`decide` 的例外印 1 行 `rm_guard：解析失敗，放行（…）` 到 stderr，不輸出判定。輸入不是 JSON 時：沒有輸出，exit 0（由共用的 `read_input` 處理） | PASS |
| 5. 只用標準函式庫 | 匯入 `json`、`os`、`re`、`shlex`、`sys`，另用同目錄的 `display_guard`、`common` | PASS |
| 6. 測試 | `test_rm_guard.py`：5 個測試 OK。`test_display_guard.py`：98 個 OK。`test_hooks_io.py`：23 個 OK | PASS |
| 實際作用 | qa 的工作階段送 `rm -f $S/rmguard-probe-nonexistent`：被擋下，回覆 `改寫成 rm -f "${S:?}/rmguard-probe-nonexistent"` | PASS |
| 7. PR 內文與 CI | review 與 platform 的項目 | 不適用 |

## 其他

- 改寫的指令會拿掉前面的包裝指令：`sudo rm $X/a` 的建議是 `rm "${X:?}/a"`，沒有 `sudo`。`command rm`、`/bin/rm` 也一樣。照建議執行時，權限可能不同。
- 引號不成對的指令（`rm "$X`）：不算解析失敗，回覆 `deny`，建議的指令是 `rm "\"${X:?}"`，格式不對。這種指令本身也執行不了，影響小。

## v0.19.0-rc.4 驗收（最終 rc）

- **版本：** v0.19.0-rc.4
- **對象：** `043bc511` 的 `tools/hooks/`（用 `git archive` 取出）。這個任務只有工具，執行檔不含 hook。
- **判定：** PASS。

### 方式

- 執行 `043bc511` 的 3 個測試檔：`test_rm_guard.py`、`test_display_guard.py`、`test_hooks_io.py`（`python3 -I -B`）。
- 用 1 個 Python 程式把驗收條件中 23 個例子送進 2 個 `rm_guard.py`（`043bc511` 與主 tree），比較輸出。
- 在 qa 的工作階段送 1 個 `rm -f $S/<不存在的檔>`，確認 hook 有作用。

### 結果

| 項目 | 結果 | 判定 |
|---|---|---|
| 1. 擋下 | 13 個例子都是 `deny`（和 main 驗收的 13 個相同） | PASS |
| 2. 放行 | 10 個例子都沒有輸出（和 main 驗收的 10 個相同，包含 `rmdir $X`） | PASS |
| 3. 回覆的格式 | `hookSpecificOutput` 有 `hookEventName: PreToolUse`、`permissionDecision: deny`、`permissionDecisionReason`。理由 1 句，附改寫後的指令，例如 `rm -rf "${S:?}/x"` | PASS |
| 4. 解析失敗時放行 | 輸入不是 JSON：沒有輸出，exit 0。程式碼的例外處理印 `rm_guard：解析失敗，放行（…）` 到 stderr | PASS |
| 5. 只用標準函式庫 | 匯入 `json`、`os`、`re`、`shlex`、`sys` | PASS |
| 6. 測試 | `test_rm_guard.py` 5 個 OK。`test_display_guard.py` 98 個 OK。`test_hooks_io.py` 23 個 OK | PASS |
| 實際作用 | qa 的工作階段送 `rm -f $S/rmguard-probe-rc4-nonexistent`：被擋下，回覆 `改寫成 rm -f "${S:?}/rmguard-probe-rc4-nonexistent"` | PASS |
| 7. PR 內文與 CI | review 與 platform 的項目 | 不適用 |

### 和主 tree 的 hook 比較

- 23 個例子中，判定相同的有 22 個。不同的是 `rmdir $X`：`043bc511` 放行，主 tree 擋下。
- 13 個擋下的例子，理由的文字不同：主 tree 寫「rm、rmdir 的路徑…」，`043bc511` 寫「rm 的路徑…」。
- `sudo rm`、`command rm`、`/bin/rm`、`/usr/bin/rm` 的改寫：主 tree 保留前面的包裝指令，`043bc511` 拿掉。
- 這些差異來自切線後合併到 main 的 TD-HOOK-RM-VAR-FIX（`0733c66e`）與 TD-HOOK-RMDIR（`2cd6f2c0`），屬於 0.20.0。不是 rc.4 的退步。
- hook 實際從主 tree 執行，所以工作階段用的是主 tree 的版本。
