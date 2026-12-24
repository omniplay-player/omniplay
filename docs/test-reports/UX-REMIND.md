# 測試報告：UX-REMIND

- **Issue／PR：** issue #549，PR #554（分支 `UX-REMIND`，head `06eef167`）
- **Review：** PASS（`cb89e318`，design 審查）。之後 2 次合併 main 都由 platform 用 range-diff 判定 PASS：`43869c42`（作者解 `latest` 衝突），`06eef167`（platform 照決定 187 解 `lang` 衝突）
- **合併 commit：** `6393f8d6`
- **版號線：** 0.20.0 目標任務。不 pick
- **日期：** 2026-12-24

## 改動檔案（合併 commit 相對 main）

```
 docs/design/UX-REMIND.md                    |  54 +++++++
 docs/design/UX-REMIND/*.png（2 張）         | Bin
 src/bin/omniplay/commands/browse.rs         |  14 ++
 src/browse.rs                               | 117 +++++++++++++-
 src/browse_details.rs                       | 241 ++++++++++++++++++++++++++--
 src/browse_home.rs                          |  79 +++++++--
 src/browse_remind.rs                        | 148 +++++++++++++++++
 src/catalog.rs                              | 169 ++++++++++++++++++-
 src/lib.rs                                  |   1 +
 src/netdelay.rs                             |   9 ++
 src/service.rs                              |  34 ++++
 tests/fixtures/browse/titles-ux-remind.json |   5 +
 13 files changed, 836 insertions(+), 35 deletions(-)
```

- 「即將上線」的提醒鈴（REQ-UX-082）。

## 檢查程序

1. 決定 187 的機械式衝突：在 `wt/platform-merge` 把 main（`b3e1f54f`）合併進 `UX-REMIND`。`FakeSource` 初始值保留 UX-REMIND 的 `reminders` 與 main 的 `lang`。
2. 解完後經 `tools/lowload.sh --max 99 --hold 1` 跑 build、test、clippy、regress，通過後 push 功能分支（`06eef167`）。
3. 等 PR 的 Actions 通過。目標任務行有 UX-REMIND。
4. 經 `tools/lowload.sh --max 99 --hold 1` 執行 `tools/issue.py merge 554`。

## 結果

| 項目 | 指令或步驟 | 結果 |
|---|---|---|
| 機械式合併的 build、test、clippy | 第 2 步 | 都通過。lib passed 1348。第 1 次只有 `twterms_speed` 超時，重跑通過 |
| 機械式合併的 regress | 第 2 步 | `summary pass=16 diff=0`（基準是 UX-NAV-LANG 的 regress） |
| PR 的 Actions | `gh pr checks 554` | `linux` pass（9m35s），`windows` pass（5m2s） |
| build、test、clippy | 第 4 步，第 2 次 | 都通過。lib passed 1348，bin passed 31，failed 0。clippy 用 `-D warnings` 通過。log `docs/test-reports/.merge-PR-554.log` |
| 合併與 push | 第 4 步 | `6393f8d6`，已 push main。作者都是 `wusung` |

## 其他

- 第 4 步第 1 次只有 `subs_twterms::tests::twterms_speed` 失敗（116.2 ms，上限 50 ms，`load_max` 110.53）。lead 決定：重跑 1 次通過即可，修正是 TD-TEST-TWTERMS-SPEED（#617）。第 2 次 `load_max` 121.40，通過。
- 合併 commit 的 `src/` 和第 2 步驗過的 `06eef167` 相同，regress 沿用第 2 步的結果。
- 合併後 UX-RATING-NF（PR #605）在 6 個檔案和 main 衝突，已退回作者。UX-REMIND-BILLBOARD（PR #611）的作者要合併 main 後再更新 PR。
- 實際提醒由 qa 實測。已刪除 worktree `../wt/UX-REMIND-design-256/`，分支保留。
