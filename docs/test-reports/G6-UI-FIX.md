# 測試報告：G6-UI-FIX

- **Issue／PR：** issue #23，PR #24（head `18fdd22`）
- **Review：** PASS（PR #24 留言，沒有建議）
- **合併 commit：** `ca4a1be`（`tools/issue.py merge 24`）
- **版號線：** v0.2.0 目標任務
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-14

## 改動檔案（合併 commit 相對 main）

```
 src/ui.rs | 18 ++++++++++++++----
 1 file changed, 14 insertions(+), 4 deletions(-)
```

PR 頁面另外列出的 `docs/qa/G6-INDEX.md` 與 `tasks/backlog.md` 不屬於本任務，原因是當時 origin/main 落後。

## 檢查程序

1. 確認主 tree 暫存區是空的，而且沒有進行中的合併。
2. 執行 `tools/issue.py merge 24`。
3. 在主 tree 重新 build，用主 tree 的 `tools/headless.sh` 跑驗收條件 1、2、4。聲音送到 null sink `nfnull`。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 116 passed，另 1 passed，0 failed |
| 合併與 push | `tools/issue.py merge 24` | `MERGED PR #24 (G6-UI-FIX) as ca4a1be; pushed main` |
| 驗收條件 1 | `NFVIEW_UI_SCRIPT="3:key=space;5:seek=300;8:seek=584;11:key=space;16:key=right;20:key=q" tools/headless.sh ./target/release/nfview test-play 30` | exit 0，輸出如下 |
| 驗收條件 2 | `NFVIEW_NO_AUDIO=1 NFVIEW_UI_SCRIPT="3:track=de;5:track=en;7:key=q" tools/headless.sh ./target/release/nfview test-play 30 --content angel` | exit 0，輸出如下 |
| 驗收條件 4 | `tools/headless.sh ./target/release/nfview test-play 30` | exit 0。`dropped=3 (0.42%)`，`p95|err|=5.6ms`，`frames=8/8`，`nonmono=0` |
| core dump | `coredumpctl list --since -10min` | 沒有新項目 |

驗收條件 1：

```
[ui] t=5.648 seek done target=300.000 first_pts=300.000 frame_ms=648 resume_ms=- sync_p95_2s=-
[ui] t=8.555 seek done target=584.000 first_pts=584.000 frame_ms=554 resume_ms=- sync_p95_2s=-
[ui] t=19.680 seek done target=598.968 first_pts=599.000 frame_ms=1623 resume_ms=1647 sync_p95_2s=3.8ms
frames: shown=211 dropped=0 (0.00%) span=18.87s avg_fps=11.13
cdm: nonmono=0 decode_errors=0
```

- 暫停中有 2 行 `seek done`：`frame_ms` 是 648 與 554，`resume_ms=-`。
- 播放中的 `seek done`：`frame_ms=1623`，小於等於 `resume_ms=1647`。
- 腳本有跳到 584，`test-play 30` 沒有提早結束。G6-SEEK-FIX 已把 `limit_secs` 改成實際播放時間。

驗收條件 2：

```
[test-play] content=angel audio tracks: en es fr it de
[ui] t=3.013 audio track=de via=script ignored (no audio)
[ui] t=5.025 audio track=en via=script pos=2.547 (current track; unchanged)
```

切到 `de` 時印 `ignored (no audio)`，沒有切換行。`en` 是目前的音軌，所以印 `unchanged`。

驗收條件 3 是程式碼說明或單元測試。review 已確認，platform 沒有另外驗證。

## 交給 qa

- 依 issue #23 的驗收條件 1、2、4 實測，加主 tree 的 `tools/headless.sh`。
- 修正前的 `test-play <秒數>` 是播放位置上限（G6-UI 報告的注意事項）。G6-SEEK-FIX 改成實際播放時間後，跳轉腳本不需要再用 `test-play 900`。
