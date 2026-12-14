# 測試報告：DEF-SEEK-FROM

- **Issue／PR：** issue #49，PR #51（head `1b2b92c`）
- **Review：** PASS（PR #51 留言）
- **合併 commit：** main `e054fe4`（`tools/issue.py merge 51`，父 commit `68ae980`）
- **release/v0.2.0：** cherry-pick `e66788a`（`-x -m 1`，手動解 2 處衝突，lead 指示）。還沒 push，下次出 rc 時由 `release.py rc` push
- **版號線：** v0.2.0 的修正。也在 v0.3.0 的目標任務中（lead 決定 48，pm `c5dd2cf`）
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-14

## 改動檔案（合併 commit 相對 main）

```
 src/bin/nfview/commands/test_seek.rs |  4 ++--
 src/engine.rs                        | 33 +++++++++++++++++++++++++++------
 2 files changed, 29 insertions(+), 8 deletions(-)
```

沒有新增相依套件。

## 合併到 main

1. 第一次執行 `tools/issue.py merge 51` 被拒絕：DEF-SEEK-FROM 不在 v0.3.0 的目標任務中。platform 沒有用 `--force`，在 issue 留言並通知 lead。
2. lead 決定 48：不用 `--force`。pm 把 DEF-SEEK-FROM 加進 next.md（`c5dd2cf`）。
3. 再執行 `tools/issue.py merge 51`，合併成功。

## cherry-pick 到 release/v0.2.0

1. `tools/release.py pick 0.2.0 e054fe4`：`RELEASE FAIL cherry-pick e054fe4 conflicts on release/v0.2.0`。工具自動中止，release 分支沒有改變。
2. 在 release worktree 手動執行 `git cherry-pick -x -m 1 e054fe4`。只有 `src/engine.rs` 2 處衝突，`test_seek.rs` 自動合併。和 lead 的試算相同。
3. 依 lead 的指示解衝突：
   - 衝突 1（`set_audio_track_at` 的 `EventReport`）：保留 release 那一行，只把 `from: Some(secs)` 改成 `from: secs`。沒有加 `gap_ms`、`how`。
   - 衝突 2（測試的 track `EventReport`）：保留 release 那一行，只把 `from: None` 改成 `from: 0.0`。沒有加 `gap_ms`。保留新測試 `seek_from_before_the_clock_starts`。
4. 在 release worktree build 與 test：通過。
5. `git cherry-pick --continue`，commit `e66788a`。標題是 `Merge branch 'DEF-SEEK-FROM'`，內文有 `(cherry picked from commit e054fe4…)`。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| main build | `cargo build --release --locked --bins`（platform-merge） | exit 0 |
| main test | `cargo test --release --locked`（platform-merge） | exit 0。lib 240 passed，1 ignored，另 1 passed，0 failed（合併前 lib 239 個） |
| 合併與 push | `tools/issue.py merge 51` | `MERGED PR #51 (DEF-SEEK-FROM) as e054fe4; pushed main` |
| release build | `cargo build --release --locked --bins`（release worktree） | exit 0 |
| release test | `cargo test --release --locked`（release worktree） | exit 0。lib 139 passed，1 ignored，另 1 passed，0 failed（rc.1 是 138 個，加 1 個新測試） |
| 驗收條件 1（main） | `tools/headless.sh ./target/release/nfview test-seek "3:seek=300;6:back=10;9:fwd=10;11:pause;12:seek=600;14:play;17:seek=878;30:quit"` | exit 0。5 行 `[seek]` 的 `from=` 都是數字，沒有 `from=-` |
| 時鐘開始前跳轉（main） | `tools/headless.sh ./target/release/nfview test-seek "0:seek=300;0.1:seek=500;8:quit"` | exit 0。第 1 次 `from=0.000`，第 2 次 `from=300.000` |
| core dump | `coredumpctl list --since -10min` | 沒有項目 |

驗收條件 1 的輸出：

```
[seek] target=300.000 clamped=300.000 first_pts=300.000 frame_ms=920 resume_ms=1156 sync_p95_2s=0.9 from=0.917 superseded=1
[seek] target=291.833 clamped=291.833 first_pts=291.875 frame_ms=2896 resume_ms=2948 sync_p95_2s=- from=301.833 superseded=1
[seek] target=301.857 clamped=301.857 first_pts=301.875 frame_ms=1221 resume_ms=1268 sync_p95_2s=12.3 from=291.857 superseded=1
[seek] target=600.000 clamped=600.000 first_pts=600.000 frame_ms=506 resume_ms=- sync_p95_2s=- from=302.628
[seek] target=878.000 clamped=878.000 first_pts=878.000 frame_ms=1138 resume_ms=1184 sync_p95_2s=3.0 from=602.958
ended=1 played=888.039 duration=888.000
```

時鐘開始前跳轉：

```
[seek] t=0.541 action=seek=300 pos=-
[seek] t=0.541 action=seek=500 pos=300.000
[seek] target=300.000 clamped=300.000 first_pts=- frame_ms=- resume_ms=- sync_p95_2s=- from=0.000 superseded=1
[seek] target=500.000 clamped=500.000 first_pts=500.000 frame_ms=2398 resume_ms=2450 sync_p95_2s=1.4 from=300.000
```

- `resume_ms` 最大 2948 ms，`sync_p95_2s` 有一次 12.3 ms。這兩個欄位的計算本任務沒有改。和之前的合併一樣，可能和網路有關。

## 交給 qa

- 依 issue #49 驗收條件 1、2，用 main 的執行檔實測。
- release/v0.2.0 的修正，要等出 rc.2 後再用 `nfview-rc` 實測。
