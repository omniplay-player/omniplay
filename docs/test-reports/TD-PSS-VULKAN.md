# 測試報告：TD-PSS-VULKAN

- **Issue／PR：** issue #127，PR #151（head `819f705`）
- **Review：** 第 2 輪 PASS（PR #151 留言）
- **合併 commit：** `388bccd`（`tools/issue.py merge 151`）
- **版號線：** v0.4.0，也列入 v0.3.1 hotfix（本地分支 `TD-PSS-VULKAN-v0.3`）
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-15

## 改動檔案（合併 commit 相對 main）

```
 docs/perf/memory.md      |  58 +++++++++++
 docs/usage.md            |  36 +++++++
 src/bin/omniplay/main.rs |   2 +
 src/browse.rs            |   2 +
 src/gpu_select.rs        | 265 +++++++++++++++++++++++++++++++++++++++++++++++
 src/lib.rs               |   1 +
 src/ui.rs                |   4 +
 7 files changed, 368 insertions(+)
```

wgpu 只用 Vulkan 後端。`main` 開頭依 `boot_vga` 的 vendor 設定 `VK_LOADER_DRIVERS_SELECT`，只載入顯示用 GPU 的驅動（決定 70）。

## 檢查程序

1. 合併經 `tools/lowload.sh --max 99` 取得 `nfperf.lock` 後執行，再執行 `tools/issue.py merge 151`。
2. 合併後，把 platform-merge 的 `omniplay`（`f21b9b3`）複製出來實測。`f21b9b3` 和 `388bccd` 的程式差異：`388bccd` 多了 UX-NEXT 的空檔 `src/player_next.rs`，`src/lib.rs` 多 1 行 `pub mod`。不影響執行。
3. base 是 D1-PLAY 合併後（`25944b4`）的 `omniplay`。
4. 全部經 `tools/lowload.sh --max 4` 執行。每次用新的暫時 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME`。只用 Sintel。
5. 量測：`headless.sh omniplay test-play 45` 開始 8 s 後，`tools/measure.sh '^<執行檔路徑> test-play' 30`。base 與新版各 1 次。
6. regress 的 base 是 D1-PLAY 合併後的結果檔。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 357 passed，2 ignored，0 failed（合併前 351） |
| clippy | `cargo clippy --release --locked --all-targets -- -D warnings`（platform-merge） | exit 0 |
| 合併與 push | `tools/issue.py merge 151` | `MERGED PR #151 (TD-PSS-VULKAN) as 388bccd; pushed main` |
| 條件 1：base | `measure.sh`，`test-play` | `cpu_avg=25.8% cpu_max=29.0% pss_avg=341MiB pss_max=344MiB procs=1 secs=30 samples=30 partial=0` |
| 條件 1：新版 | 同上 | `cpu_avg=25.6% cpu_max=31.1% pss_avg=245MiB pss_max=249MiB procs=1 secs=30 samples=30 partial=0` |
| 條件 2：log | 新版 `test-play 45` | `gpu drivers=radeon reason=boot-vga-0x1002 vulkan=true`。base 與新版都是 `frames: shown=1080 dropped=0` |
| 條件 3：使用者設定 | `VK_LOADER_DRIVERS_SELECT=nosuchdriver headless.sh omniplay test-play 15` | exit 0。`gpu drivers=user reason=user-set-VK_LOADER_DRIVERS_SELECT vulkan=false`。`frames: shown=360 dropped=0` |
| 條件 5：regress | `tools/regress.sh --base <25944b4 的結果>` | `summary pass=16 diff=0`，exit 0 |

- 量測那次 `lowload=1`，`load_max=3.96`。avg PSS 少 96 MiB，在 300 MiB 以內。CPU 差 0.2 個百分點。
- regress 跑了 2 次，都是 16/0。2 次的 `load_max` 是 4.35 與 4.12，`lowload=0`。原因是本機有 3 個不屬於本專案的 `qemu-system-x86` 持續使用 CPU。regress 的同步誤差在門檻內，所以採用。
- 條件 3：設定不存在的驅動時沒有 Vulkan adapter，程式不覆寫使用者的設定，改用 GL 播放。
- 第 1 次量測（`lowload=0`，`load_max=4.39`）是 base 332 MiB、新版 243 MiB，不採用。

## 沒有驗證的項目

- 條件 1 的 `browse --fake` 量測與 `pss_breakdown.sh` 分類：以 PR 內文為準。
- 條件 4（設定後沒有 adapter 時改載入全部驅動）：以 PR 內文與單元測試為準。

## v0.3.1 hotfix

- 等 qa 驗收、pm 判定 Done 後，照 issue #127 lead 留言的順序 pick：`b7cd7c9`，再 `TD-PSS-VULKAN-v0.3` 的 4 個 commit，再 `1b3e9e3`（`docs/usage.md` 改成 `nfview`）。

## 交給 qa

- 照 issue #127 的驗收條件。
