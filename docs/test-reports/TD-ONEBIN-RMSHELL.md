# 測試報告：TD-ONEBIN-RMSHELL

- **Issue／PR：** issue #282，PR #283（head `47907e5`）
- **Review：** PASS（issue #282 lead 留言）
- **合併 commit：** `b574830`（`tools/issue.py merge 283`）
- **版號線：** v0.5.0
- **日期：** 2026-12-17

## 改動檔案（合併 commit 相對 main）

```
 docs/usage.md         |  19 ++----
 tools/release.py      | 104 +++++++++++++++----------------
 tools/test_release.py | 169 ++++++++++++++++++++++++++++----------------------
```

`release.py` 不再建立 `nfview`、`nfplay` 相容外殼。`link()` 刪除 0.4.0 的 4 個外殼與指向舊安裝的連結。v0.3.x 的安裝方式已移除。

## 檢查程序

1. 合併前確認 PR head 是 `47907e5`。`git merge-tree` 對 main 沒有衝突。
2. 合併經 `tools/lowload.sh --max 99 --hold 1` 取得 `nfperf.lock` 後執行（等待 1 s），再執行 `tools/issue.py merge 283`。
3. 在主 tree 執行 `python3 -I -B tools/test_release.py`。
4. 模擬 0.5.0 的 rc 與 promote：
   1. 建立暫時的根目錄，用 `OMNIPLAY_RELEASE_ROOT` 指定。
   2. 把 `~/.local/bin` 中實際的 4 個 0.4.0 外殼複製進去。
   3. 加 `omniplay`、`omniplay-rc` 連結與 1 個自己的檔案 `mine`。
   4. 呼叫 `install()` 與 `link()`。
   5. 腳本只讀 `~/.local/bin`，不寫入。
5. 用 `rg -n 'nfplay|nfview' docs/usage.md` 檢查驗收 4。

這次合併沒有改 `src`，執行檔不變，所以沒有執行 regress。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| build、test、clippy | `tools/issue.py merge 283`（platform-merge） | 都通過。lib 720 passed，4 ignored，0 failed。`omniplay` 執行檔 23 passed。log `docs/test-reports/.merge-PR-283.log` |
| 合併與 push | 同上 | `MERGED PR #283 (TD-ONEBIN-RMSHELL) as b574830; pushed main` |
| `test_release.py` | 主 tree | `Ran 11 tests`，`OK` |
| rc 0.5.0 | `install("v0.5.0-rc.1")`，`link(dest, "-rc")` | 印 `removed old shells: nfview nfview-rc nfplay nfplay-rc`。剩 `mine`、`omniplay`、`omniplay-rc`。`omniplay-rc` 指向 0.5.0，`omniplay` 仍指向 0.4.0 |
| promote 0.5.0 | `link(dest, "")` | 回傳 `['omniplay']`。`omniplay` 指向 0.5.0。0.4.0 的安裝目錄保留，`mine` 保留 |
| 實際的 `~/.local/bin` | 模擬後 | 4 個外殼都還在，沒有改動 |
| 驗收 4 | `rg -n 'nfplay\|nfview' docs/usage.md` | 5 行，都是舊資料目錄的路徑（第 53、57、58、59、71 行） |

## 注意事項

- 下次 `release.py rc 0.5.0` 會刪除 `~/.local/bin` 中的 `nfview`、`nfview-rc`、`nfplay`、`nfplay-rc`。
- `docs/workflow/release.md` 第 89 行仍寫 v0.3.x hotfix 用 `nfview-rc`。PR #283 已把這點交給 lead。

## 沒有驗證的項目

- 實際執行 `release.py rc`：要等 0.5.0 切線。
