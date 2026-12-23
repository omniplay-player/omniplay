# 測試報告：X1-WIN-UI-FAKE

- **Issue／PR：** issue #511，PR #515（head `50665954`）
- **Review：** PASS（head `50665954`）
- **合併 commit：** `b8959f18`（`tools/issue.py merge 515`）
- **版號線：** v0.17.0（pm 在 `a442f7c3` 列入目標任務）。只合併到 main，不 pick 到 `release/v0.16.0`
- **日期：** 2026-12-24

## 改動檔案（合併 commit 相對 main）

```
 src/platform/windows.rs | 29 +++++++++++++++++++++++++++++
 src/subs_render.rs      | 43 +++++++++++++++++++++++++++++++++++++++++++
 2 files changed, 72 insertions(+)
```

- Windows 加 2 個後備字型：`malgun.ttf`（韓文）與 `seguisym.ttf`（符號），接在正黑體之後。
- 字型的程式碼在 `#[cfg(windows)]` 內。Linux 的字型路徑不變。

## 檢查程序

1. 合併前確認 PR head 是 `50665954`，最新 review 的 head 也是它。用 `git merge-tree` 確認和 main 沒有衝突。
2. 本任務在 0.17.0 目標任務中（`a442f7c3`）。沒有用 `--force`。
3. 確認 PR 的 Actions 通過。確認 `git log origin/main..main` 的作者都是 `wusung`。
4. 合併經 `tools/lowload.sh --max 20 --hold 30` 執行 `tools/issue.py merge 515`。
5. 在合併 log 找字型的測試。
6. 執行 `tools/regress.sh`。新版是合併後的執行檔，基準是 DEF-EP-UNRELEASED 的 regress。
7. 用 `browse --fake` 比對前一版（`58b397c1`）與新版：選設定檔，開第 1 張卡片，按播放，7 秒後按 `Esc`。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| build、test、clippy | `tools/issue.py merge 515`（platform-merge） | 都通過。合計 passed 1159＋31＝1190，failed 0（前次 1189，多 1 個）。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-515.log` |
| 字型的測試 | 第 5 步 | `fallback_fonts_truetype_only`、`cjk_font_order_and_index`、`cjk_font_needs_the_face`、`fonts_dir_from_windir` 都是 `ok` |
| regress | 第 6 步 | `summary pass=16 diff=0` |
| 假資料：播放 | 第 7 步 | 2 版的 log 行相同：`play service=netflix`、`playing`、`play end ... via=Esc license released` |
| PR 的 Actions | `gh pr checks 515` | `linux` pass（7m59s），`windows` pass（4m13s） |
| 合併與 push | 同 build | `MERGED PR #515` 為 `b8959f18`，已 push main。作者都是 `wusung`。issue #511 已關閉 |

## 其他

- 合併時 `lowload=1`（`load_max` 17.32）。
- Windows 的字形與版面由 swe 在 home 實機確認（PR 內文）。PR 內文列出沒有驗的項目，例如實體按鍵、觸控板、150% 縮放。
- home 的 PR，本機沒有 worktree。
