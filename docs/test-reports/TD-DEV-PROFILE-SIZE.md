# 測試報告：TD-DEV-PROFILE-SIZE

- **Issue／PR：** issue #596，PR #601（分支 `TD-DEV-PROFILE-SIZE`，head `35695348`）
- **Review：** PASS（head `35695348`）
- **合併 commit：** `1c5a97db`
- **版號線：** 0.20.0 目標任務。不 pick
- **日期：** 2026-12-24

## 改動檔案（合併 commit 相對 main）

```
 Cargo.toml | 8 ++++++++
 1 file changed, 8 insertions(+)
```

- `[profile.dev]` 加 `debug = "line-tables-only"`，`[profile.dev.package."*"]` 加 `debug = false`（決定 185）。release profile 不變。

## 檢查程序

1. 確認 PR head 是 `35695348`，最新 review 是 PASS，head 相同。用 `git merge-tree` 確認和 main 沒有衝突。
2. 確認 PR 的 Actions 都通過。目標任務行有 TD-DEV-PROFILE-SIZE。
3. 經 `tools/lowload.sh --max 99 --hold 1`（決定 79）執行 `tools/issue.py merge 601`。
4. 執行 `tools/regress.sh`。新版是合併後的執行檔，基準是 UX-NAV-LANG 的 regress。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| PR 的 Actions | `gh pr checks 601` | `linux` pass（7m19s），`windows` pass（7m25s） |
| build、test、clippy | 第 3 步，第 2 次 | 都通過。lib passed 1330，bin passed 31，failed 0。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-601.log` |
| 合併與 push | 第 3 步 | `1c5a97db`，已 push main。作者都是 `wusung` |
| regress | 第 4 步 | `summary pass=15 diff=1`。`play.frames` 720（基準 705，基準在高負載下量到） |

## 其他

- 第 1 次合併時 `cargo test` 有 1 個失敗：`subs_twterms::tests::twterms_speed` 95.5 ms，上限 50 ms，`load_max` 98.59。這個 PR 只改 dev profile，`cargo test --release` 不受影響。第 2 次（`load_max` 98.83，`lowload=1`）通過。
- regress 時 `load_max` 102.62，`lowload=0`。唯一的差異是基準偏低，這次回到 720。
- release 執行檔不受影響，qa 不必另測。已刪除 worktree `../wt/TD-DEV-PROFILE-SIZE-swe-274/`，分支保留。
