# 測試報告：DOC-MEASURE-2

- **Issue／PR：** issue #77，PR #78（head `b8d3062`）
- **Review：** PASS（PR #78 留言）
- **合併 commit：** `e84f11c`（`tools/issue.py merge 78`，父 commit `3542c19`）
- **版號線：** v0.3.0
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-14

## 改動檔案（合併 commit 相對 main）

```
 docs/workflow/measure.md | 33 +++++++++++++++++----------------
 tools/regress.sh         |  3 ++-
 2 files changed, 19 insertions(+), 17 deletions(-)
```

把 lead 決定 53 寫進 `docs/workflow/measure.md`，並修正 `tools/regress.sh` 的 REQ 編號註解。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 255 passed，1 ignored，另 1 passed，0 failed（和合併前相同） |
| 合併與 push | `tools/issue.py merge 78` | `MERGED PR #78 (DOC-MEASURE-2) as e84f11c; pushed main` |
| 驗收條件 3（一行試播） | `rg -n 'REQ-PLAY-112' tools/regress.sh; shellcheck tools/regress.sh && echo ok` | rg 0 筆（結束碼 1），shellcheck 印 `ok` |
| 驗收條件 3 | `git diff e84f11c^1 e84f11c -- tools/regress.sh` | 只有註解行。見下方 |
| 驗收條件 1 | `rg -c '決定 53' docs/workflow/measure.md` | 12 行註明出處 |
| 驗收條件 2 | `rg -n '^## ' docs/workflow/measure.md` | 沒有「待決定」一節 |
| 驗收條件 4 | `node ~/.claude/skills/sttc/scripts/sttc_lint.mjs docs/workflow/measure.md` | `0 finding(s)` |

`tools/regress.sh` 的 diff：

```
-#   play.dropped_pct      "frames: ... dropped=<n> (<P>%)"                now <= base + 0.5 and now < 1 (REQ-PLAY-112)
+#   play.dropped_pct      "frames: ... dropped=<n> (<P>%)"                now <= base + 0.5 and now < 1 (REQ-PLAY-102)
+#                         test-play 30 is a regression comparison, not the REQ-PLAY-102 acceptance (60 s).
```

## 交給 qa

- 文件任務，沒有可執行的驗收項目。量測規則以 `docs/workflow/measure.md` 為準。
