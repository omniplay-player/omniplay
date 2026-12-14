# 測試報告：TD-REGRESS

- **Issue／PR：** issue #69，PR #70（head `e7439e1`）
- **Review：** PASS（PR #70 留言）
- **合併 commit：** `ccd1b3b`（`tools/issue.py merge 70`，父 commit `43a12b3`）
- **版號線：** v0.3.0
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-14

## 改動檔案（合併 commit 相對 main）

```
 tools/regress.sh | 177 +++++++++++++++++++++++++++++++++++++++++++++++
 1 file changed, 177 insertions(+)
```

## 檢查程序

1. 確認主 tree 暫存區是空的，而且沒有進行中的合併。
2. 執行 `tools/issue.py merge 70`。
3. 在主 tree 跑一行試播：連跑 2 次，第 2 次和第 1 次比較。
4. 把基準檔的 `play.nonmono` 改成 1，再比較 1 次。
5. 結果檔放在 scratchpad。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 255 passed，1 ignored，另 1 passed，0 failed（和合併前相同） |
| 合併與 push | `tools/issue.py merge 70` | `MERGED PR #70 (TD-REGRESS) as ccd1b3b; pushed main` |
| 驗收條件 1（第 1 次） | `tools/regress.sh --out <scratchpad>/r1.txt` | exit 0。結果檔見下方，`<out>.log` 有原始輸出 |
| 驗收條件 3（第 2 次比較） | `tools/regress.sh --out <scratchpad>/r2.txt --base <scratchpad>/r1.txt` | exit 0。`summary pass=16 diff=0` |
| 驗收條件 2、3（改壞基準檔） | 基準檔 `play.nonmono=1` | exit 1。`DIFF play.nonmono base=1 now=0 rule=exact`，`summary pass=15 diff=1` |
| shellcheck | `shellcheck tools/regress.sh` | 沒有警告 |
| core dump | `coredumpctl list --since -10min` | 沒有項目 |

第 1 次的結果檔：

```
bin=/home/foxdie/Projects/netflix-linux-poc/netflix-linux-poc/target/release/nfview
commit=v0.2.0-rc.1-202-gccd1b3b
load_start=28.40
load_end=37.20
play.exit=0
play.frames=720
play.dropped_pct=0.00
play.p95_err_ms=3.4
play.nonmono=0
audio.exit=0
audio.samples=938
audio.diff_ms=+0.00
audio.peak=0.925
audio.rms=0.0372
audio.clock_max_ms=0.8
index.exit=0
index.fragments=222
index.duration=ok
index.tfdt=ok
index.range_requests=11
index.range_206=all
```

- 第 2 次：`load_start=44.31`、`load_end=50.37`，`play.p95_err_ms=5.9`。負載很高，但仍在容許誤差內，所以 PASS。
- 3 個指令都經主 tree 的 `headless.sh` 執行，聲音送到 `nfnull`。

## 之後的用法

- 依 lead 的說明，platform 的測試報告與 qa 報告的回歸欄位，可以改用 `tools/regress.sh`。
- 出 rc 後用 `--bin ~/.local/bin/nfview-rc`。

## 交給 qa

- 工具任務，沒有播放的驗收項目。是否需要 qa 核對，由 pm 判定。
