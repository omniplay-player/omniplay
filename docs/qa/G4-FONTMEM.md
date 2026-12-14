# QA 報告：G4-FONTMEM

- **判定：** PASS
- **版本：** main `76a97db`（合併 commit `68f8682`）。不是 rc。出 rc 後要用 `nfview-rc` 重測。
- **執行檔：** 改後用主 tree 的 `target/release/nfview`（04:51:19 build，HEAD `2e15adf`，和 `76a97db` 相比只多了 ui 模組骨架）。改前用 `79be28f` 的暫時 build（見下方）。
- **日期：** 2026-12-14
- **Netflix 實測：** 不需要。

## 驗收條件結果

| 條件 | 結果 | 證據 |
|---|---|---|
| 1. 改後的 `pss_avg` 至少少 25 MiB | PASS | 改前 157 MiB，改後 120 MiB，少 37 MiB |
| 2. 兩個 `.ttc` 映射的 Rss、Pss | PASS | Regular：Rss 5440 kB，Pss 595 kB。Bold：Rss 2560 kB，Pss 466 kB |
| 3. 樣式不變 | PASS | 4 張截圖和 G4-RENDER 的描述一致 |
| 4. `cargo test --lib subs` | PASS | `35 passed; 0 failed`，含 `face_index_drops_instance_bits`、`mmap_reads_file`、`many_bottom_cues_stay_inside_video` |
| 5. `NFVIEW_NO_CJK_FONT=1` | PASS | 印出警告，rc=0 |
| 6. `--secs inf`、`--from nan` | PASS | 都印出錯誤訊息，rc=1，沒有 panic |
| 7. clippy：本任務的檔案沒有新警告 | PASS | `subs_render.rs`、`test_subs_render.rs` 沒有警告 |

## 條件 1、2：PSS 比較

改前的執行檔：

1. 在 scratchpad 建 detached worktree：`git worktree add --detach <路徑> 79be28f`。這不會建立分支。
2. 執行 `cargo build --release --locked --bin nfview`。
3. 測完後用 `git worktree remove --force` 刪除。

兩次都在 repo 目錄執行 `./target/release/nfview test-subs-render tests/fixtures/subs/zh-Hant.vtt --secs 40`，第 4 秒起執行 `tools/measure.sh '^\./target/release/nfview test-subs-render' 30`。兩次都 rc=0。

```
before (79be28f):
cpu_avg=0.2% cpu_max=1.8% pss_avg=157MiB pss_max=157MiB procs=1 secs=30
after (main):
cpu_avg=0.3% cpu_max=1.8% pss_avg=120MiB pss_max=120MiB procs=1 secs=30
```

量測結束時，改後程序的 `/proc/<pid>/smaps` 中的 `.ttc` 映射：

```
/usr/share/fonts/noto-cjk/NotoSansCJK-Bold.ttc
Rss:                2560 kB
Pss:                 466 kB
/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc
Rss:                5440 kB
Pss:                 595 kB
```

改前的程序沒有 `.ttc` 映射。字型整個讀進 heap，所以 smaps 裡找不到這兩個檔案。

## 條件 3：樣式

指令：`nfview test-subs-render tests/fixtures/subs/zh-Hant.vtt --at <秒> --secs 3`，第 1.8 秒截視窗。4 次都 rc=0。截圖看完後已刪除。

| `--at` | 標記 | 結果 |
|---|---|---|
| 6 | `<b>` | 整句粗體，底部置中 |
| 9 | `<i><b>` | 整句斜體，「粗斜體」三字是粗斜體 |
| 11 | `line:5%` | 字幕在畫面區上方，水平置中 |
| 20 | 重疊 | 2 則都顯示，第 9 則在上，第 8 則在下 |

和 `docs/qa/G4-RENDER.md` 的同 4 項描述一致。

## 條件 5、6

```
$ NFVIEW_NO_CJK_FONT=1 nfview test-subs-render tests/fixtures/subs/zh-Hant.vtt --at 1 --secs 3
cues: 14
warning: no CJK font found (fc-match 'Noto Sans CJK TC'); subtitles use the default font, CJK text shows as boxes
font: egui default
t=1.000 cues=[0.500->2.500]
rc=0
$ nfview test-subs-render en --secs inf
Error: --secs must be a finite number, got inf
rc=1
$ nfview test-subs-render en --from nan
Error: --from must be a finite number, got NaN
rc=1
```

## 條件 4、7

`cargo test --lib subs_render` 的 8 個測試：

```
test subs_render::tests::bottom_centered_by_default ... ok
test subs_render::tests::clean_marks_and_nbsp ... ok
test subs_render::tests::face_index_drops_instance_bits ... ok
test subs_render::tests::line_sets_top ... ok
test subs_render::tests::many_bottom_cues_stay_inside_video ... ok
test subs_render::tests::overlapping_cues_stack ... ok
test subs_render::tests::position_and_align ... ok
test subs_render::tests::mmap_reads_file ... ok
```

`cargo clippy --lib --bin nfview` 的輸出中，沒有指向 `src/subs_render.rs` 或 `src/bin/nfview/commands/test_subs_render.rs` 的警告。

## v0.2.0-rc.2 重測

- **版本：** v0.2.0-rc.3（`0eea37a`）。沿用 v0.2.0-rc.2 的結果，rc.3 的差異只有 nfplay。下表的結果是 v0.2.0-rc.2（`e66788a`）的執行檔測得（pm 決定，`handoff/KICKOFF-pm.md`）
- **執行檔：** `~/.local/bin/nfview-rc`（`/home/foxdie/.local/opt/nfplay/v0.2.0-rc.2/nfview`）
- **日期：** 2026-12-14 17:17～17:18
- **執行環境：** 主 tree 的 `tools/headless.sh`，聲音送 `nfnull`。
- **結論：** 條件 2、5、6 PASS。條件 1 只記錄，見觀察。

| 項目 | 結果 | 證據 |
|---|---|---|
| 1 PSS | 只記錄 | `pss_avg=162MiB`。rc.1 是 158 MiB。main 報告的改後值是 120 MiB |
| 2 `.ttc` 映射 | PASS | Regular：Rss 5440 kB，Pss 1018 kB。Bold：Rss 2432 kB，Pss 747 kB |
| 5 沒有 CJK 字型 | PASS | 印出警告，rc=0（見 `docs/qa/G4-RENDER.md` 的 rc.2 段） |
| 6 `--secs inf`、`--from nan` | PASS | 都印出錯誤訊息，rc=1 |

- 觀察：PSS 比 main 報告的改後值多約 40 MiB，和改前值（157 MiB）相近。main 報告之後 `tools/measure.sh` 有改動（DEF-MEASURE）。差距可能來自量測方法，也可能是記憶體增加。沒有用同一版 measure.sh 量改前與改後，所以不判定。請 pm 判斷是否要重量。

原始資料：`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/rc022/`（本機，沒有 commit）。

## v0.2.0 重量（pm 要求，`0285c8e`）

- **版本：** v0.2.0（`0eea37a`）。執行檔從 `netflix-player-v0.2.0-x86_64-linux.tar.gz` 解開，和 `v0.2.0-rc.3/nfview` 用 `cmp` 比對相同。
- **改前：** `68f8682^1`（`00b02bc`）的 detached worktree，`cargo build --release --locked --bin nfview`。量完已用 `git worktree remove --force` 刪除。
- **日期：** 2026-12-14 20:05～20:14
- **方法：** 和上方「條件 1、2」相同。在執行檔所在的目錄執行 `./target/release/nfview test-subs-render tests/fixtures/subs/zh-Hant.vtt --secs 40`，第 4 秒起執行 `tools/measure.sh '^\./target/release/nfview test-subs-render' 30`。每次都經 `tools/lowload.sh --max 4 --hold 30`。
- **結論：** PASS。v0.2.0 比改前少 36 MiB（≥ 25 MiB），維持 Done。

| 執行檔 | 結束時間 | load（開始／結束／最大） | 結果 |
|---|---|---|---|
| 改前 `00b02bc` | 20:06:31 | 2.18／1.49／2.18 | `pss_avg=201MiB pss_max=201MiB`，`partial=0`，rc=0 |
| v0.2.0 | 20:14:14 | 2.88／3.17／3.21 | `pss_avg=165MiB pss_max=166MiB`，`partial=0`，rc=0 |

v0.2.0 的 `.ttc` 映射：

```
/usr/share/fonts/noto-cjk/NotoSansCJK-Bold.ttc
Rss:                2560 kB
Pss:                1326 kB
/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc
Rss:                5440 kB
Pss:                1514 kB
```

- 改前的程序沒有 `.ttc` 映射，和上方相同。
- 2 個數值都比上方 main 報告高：改前 157→201 MiB，改後 120→165 MiB。差距相近（37 與 36 MiB）。絕對值變高的原因沒有查。
- `.ttc` 的 Rss 和 main 報告相同，Pss 比較高（595→1514 kB）。Pss 依共用的程序數分攤，這次共用的程序比較少。原因沒有查。

原始資料：`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/fm2/`（本機，沒有 commit）。腳本是上一層的 `fm2.sh`。
