# 測試報告：TD-X11-FS-RAPID

- **Issue／PR：** issue #8，PR #10（head `9f97223`）
- **Review：** PASS（PR #10 留言）
- **合併 commit：** `2ad2c21`（`tools/issue.py merge 10`，父 commit `52b12ad`）
- **版號線：** v0.2.0 目標任務
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-14

## 改動檔案（合併 commit 相對 main）

```
 src/ui.rs | 75 +++++++++++++++++++++++++++++++++++++++++++++++++--------------
 1 file changed, 59 insertions(+), 16 deletions(-)
```

PR 頁面另外列出的 `docs/qa/DEF-X11-FS-POS.md` 與 `tasks/backlog.md` 不屬於本任務，原因是當時 origin/main 落後。

## 檢查程序

1. 確認主 tree 暫存區是空的，而且沒有進行中的合併。
2. 執行 `tools/issue.py merge 10`。
3. 在主 tree 重新 build，再用主 tree 的 `tools/headless.sh` 跑驗收條件 1、2。聲音送到 null sink `nfnull`。
   - 腳本：`3:key=f;3.2:key=escape;3.3:key=f;5.3:key=escape;6:key=f;6.2:key=escape;6.3:key=f;8.3:key=escape;9:key=f;9.2:key=escape;9.3:key=f;11.3:key=escape;14:key=q`
   - 腳本是 3 段：F、0.2 秒後 Esc、0.1 秒後 F、2 秒後 Esc。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0，30.60 秒 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 88 passed，0 failed |
| 合併與 push | `tools/issue.py merge 10` | `MERGED PR #10 (TD-X11-FS-RAPID) as 2ad2c21; pushed main` |
| 驗收條件 1（X11） | `NF_HEADLESS_X11=1 NFVIEW_UI_SCRIPT=<上面的腳本> tools/headless.sh ./target/release/nfview test-play 20` | exit 0。第一次進入前是 `+320+194`，最後離開後也是 `+320+194`，差 0 px |
| 驗收條件 2（Wayland） | 同一個腳本，headless.sh 預設模式 | exit 0。`restore position` 0 行，6 次 `geometry fs=false` 都是 `1280x720` |
| core dump | `coredumpctl list --since -10min` | 沒有新項目 |

X11 的頭尾：

```
[ui] t=3.003 ... fullscreen=true via=F latency=1.8ms inner=1280x720+320+194 outer=1280x720+320+194
...
[ui] t=11.395 geometry fs=false size=1280x720 inner=1280x720+320+250 outer=1280x720+320+250
[ui] t=11.646 restore position via=x11 saved=320,194 now=320,250 request=320,166
[ui] t=11.651 geometry fs=false size=1280x720 inner=1280x720+320+194 outer=1280x720+320+194
frames: shown=265 dropped=35 (11.67%) span=12.48s avg_fps=21.15
cdm: nonmono=0 decode_errors=0
```

Wayland：

```
frames: shown=300 dropped=0 (0.00%) span=12.49s avg_fps=23.93
cdm: nonmono=0 decode_errors=0
```

## 其他觀察（不在驗收條件內）

X11 快速切換時丟棄 35 張（11.67%）。同一個腳本在 Wayland 是 0%。DEF-X11-FS-POS 一般速度切換時是 0.22%。

log 中第 2 段的 F 在 t=6.708 才處理，`latency=703.6ms`。腳本時間是 t=6.0，主執行緒約停住 0.7 秒，只這一次就約 17 張。原因可能是 XWayland 在快速切換全螢幕時重建 surface 或 swapchain。這是 headless KWin 加 XWayland 的結果，實體 X11 桌面不一定相同。已轉給 lead 判斷要不要另開單。

## 交給 qa

- 依 issue #8 的驗收條件實測。X11 用 `NF_HEADLESS_X11=1` 加主 tree 的 `tools/headless.sh`。
- 驗收條件不含丟棄率。上面的 11.67% 由 lead 判斷。
