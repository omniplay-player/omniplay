# 測試報告：B3-PLAY

- **Issue／PR：** issue #32，PR #41（head `aa4b62d`）
- **Review：** 第 3 輪 PASS（PR #41 留言）
- **合併 commit：** `9be89cf`（`tools/issue.py merge 41`，父 commit `318f3c6`）
- **版號線：** v0.3.0
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-14

## 改動檔案（合併 commit 相對 main）

```
 src/bin/nfview/commands/browse.rs |  72 +++-
 src/bin/nfview/commands/play.rs   |  52 +--
 src/browse.rs                     | 813 ++++++++++++++++++++++++++++++++++++--
 src/netflix.rs                    |  45 +++
 src/ui.rs                         | 161 +++++++-
 5 files changed, 1053 insertions(+), 90 deletions(-)
```

沒有新增相依套件。

## 檢查程序

1. 確認主 tree 暫存區是空的，而且沒有進行中的合併。
2. 執行 `tools/issue.py merge 41`。
3. 在主 tree 重新 build，用主 tree 的 `tools/headless.sh` 跑驗收條件 1、2、5、6、7。`browse` 一律加 `--fake tests/fixtures/browse`，`XDG_CACHE_HOME` 用 scratchpad。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 222 passed，1 ignored，另 1 passed，0 failed（合併前 lib 217 個） |
| 合併與 push | `tools/issue.py merge 41` | `MERGED PR #41 (B3-PLAY) as 9be89cf; pushed main` |
| 驗收條件 1、2 | `NFVIEW_UI_SCRIPT="2:key=enter;4:key=enter;25:key=escape;28:key=enter;40:key=q;43:key=q" tools/headless.sh ./target/release/nfview browse --fake tests/fixtures/browse` | exit 0。2 次播放都有 `playing`、`license released`、`page=details ready`。見下方 log |
| 驗收條件 5 | 同上，播放開始 8 s 後對 nfview 送 SIGINT | 結束碼 130。有 `play end ... via=Ctrl-C license released` |
| 驗收條件 6（沒有 cookie） | `HOME=<暫存目錄> tools/headless.sh ./target/release/nfview play 81205851` | exit 1。`Error: 需要登入：找不到 Netflix 登入資料。請先執行 nfplay login，再重新播放。`，和 G7-PLAY 相同 |
| 驗收條件 6（播放回歸） | `tools/headless.sh ./target/release/nfview test-play 30` | exit 0。`dropped=0 (0.00%)`，`p95|err|=1.8ms`，`frames=8/8`，`nonmono=0` |
| 驗收條件 7 | 瀏覽 → 播放 Sintel，`tools/measure.sh '^\./target/release/nfview browse' 60` | `cpu_avg=42.5% pss_avg=333MiB`。超過 40% 與 300 MiB，但這時機器負載很高，見下一節 |
| core dump | `coredumpctl list --since -15min` | 沒有項目 |

驗收條件 1、2 的 log：

```
[browse] t=2.014 page=details open id=81034 kind=show
[browse] t=2.516 page=details ready ms=502 id=81034
[browse] t=3.018 page=episodes ready ms=502 season=1 count=12
[browse] t=5.256 playing id=95034000 title=81034 start_ms=1255
frames: shown=422 dropped=1 (0.24%) span=18.11s avg_fps=23.24
[browse] t=25.068 play end id=95034000 via=Esc license released
[browse] t=25.068 page=details back from play id=81034 season=0 episode=0
[browse] t=25.569 page=details ready ms=501 id=81034
[browse] t=28.606 playing id=95034000 title=81034 start_ms=605
frames: shown=225 dropped=0 (0.00%) span=9.86s avg_fps=22.73
[browse] t=40.012 play end id=95034000 via=Q license released
[browse] t=40.012 page=details back from play id=81034 season=0 episode=0
[browse] t=40.513 page=details ready ms=501 id=81034
[browse] t=43.000 quit via=Q
```

驗收條件 5 的 log：

```
[browse] stopping: the license is released first; press Ctrl-C again to quit now
[browse] t=12.616 play end id=95034000 via=Ctrl-C license released
[browse] t=12.599 interrupted; closing
```

### 驗收條件 7：機器負載影響量測

量測時，load average 在 17～35 之間。其他 swe 在 build，另有 qemu 在執行。所以 platform 在同樣條件下，另外量了單獨播放 `test-play` 當作對照：

| 量測 | cpu_avg | pss_avg |
|---|---|---|
| platform：`browse` → 播放 | 42.5% | 333 MiB |
| platform：`test-play`（對照） | 41.3% | 306 MiB |
| swe（PR #41）：`browse` → 播放 | 37.5% | 289 MiB |
| swe（PR #41）：`test-play`（對照） | 32.4% | 286 MiB |

- 在 platform 的量測中，`browse` 比 `test-play` 多 1.2% CPU、27 MiB PSS。
- 單獨的 `test-play` 本身就已經超過 40%。所以這次的絕對值不能拿來判定 REQ-BRW-062。
- 播放中有釋放海報：回到瀏覽頁時印出 `[poster] disk hit key=81034_1920x1080`。
- 量測工具的注意事項：`measure.sh` 每次取樣都超過 1 s，60 次取樣約需 70 s。第一次量測時，腳本在 70 s 結束播放，最後一次取樣時程序已經不在，平均值變成負數（`cpu_avg=-1.1%`、`procs=0`）。重量時把結束時間改到 120 s。

## 交給 qa

- 依 PR #41 內文的 qa 驗收步驟，用真實帳號驗收 REQ-BRW-022、062。每次播放都經 `tools/nflease.py run --`。
- REQ-BRW-062 請在機器負載低時量測，並先量 1 次單獨播放當對照。
- 用 `measure.sh` 時，播放時間要比量測秒數多 15 s 以上。
