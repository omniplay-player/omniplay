# qa 報告：TD-PSS-VULKAN

- **Issue／PR：** issue #127，PR #151（合併 commit `388bccd`）
- **版本：** 改前 `531e09d`（合併 commit 的第 1 個 parent），改後 `388bccd`。2 個版本都用 `git archive` 取出，在 scratchpad 各自 build，之後刪除 target。改後另跑 `cargo test`。不是 rc。
- **日期：** 2026-12-15 14:17～16:40
- **執行環境：** 每次都用暫時的 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME`，經主 tree 的 `tools/headless.sh`。只用 Sintel 與 `--fake`。量測與 regress 經 `tools/lowload.sh --max 4`（`nfperf.lock`）。本機有 3 個使用者的 VM，多數執行是 `lowload=0`，依 lead 決定 79 判定。
- **結論：** PASS（驗收 1～3、5、6）。驗收 4 的模擬方式見下方。

## 結果

| 條件 | 結果 | 證據 |
|---|---|---|
| 1 PSS ≤ 300 MiB | PASS | 改後 4 次：`test-play` 228、232 MiB，browse 播放 220、231 MiB。改前 4 次：323、313、320、327 MiB。決定 79 第 3 點：PSS 在 `lowload=0` 時照常採用 |
| 1 CPU ≤ 40% | PASS | 改後 `cpu_avg`：`test-play` 27.8%、26.8%，browse 播放 27.8%、27.2%。都在門檻內，依決定 79 第 2 點採用 |
| 1 分類 | PASS | `pss_breakdown.sh`：改後 4 次的 `gpu_nvidia` 都是 0.0（改前 64.3～66.3）。browse 第 2 輪的 `gpu_mesa` 從 37.4 降到 25.2，`heap` 從 20.7 降到 7.1 |
| 2 log | PASS | 改後 4 次都有 `gpu drivers=radeon reason=boot-vga-0x1002 vulkan=true` |
| 3 使用者的設定 | PASS | `VK_LOADER_DRIVERS_SELECT=nosuchdriver test-play 15`：`gpu drivers=user reason=user-set-VK_LOADER_DRIVERS_SELECT vulkan=false`，`[ui] GPU: AMD Radeon Graphics (radeonsi, ...) (Other, Gl)`。15 秒播完（`playback over`），結束碼 0 |
| 3 單元測試 | PASS | `cargo test`：`357 passed; 0 failed; 2 ignored`。`gpu_select` 6 個 ok：`user_setting_is_kept`、`no_boot_vga_loads_all`、`unknown_vendor_loads_all`、`selects_the_boot_vga_driver`、`no_adapter_removes_the_selection`、`vendor_names` |
| 4 沒有 adapter | PASS | 用 `bwrap --ro-bind /dev/null /usr/share/vulkan/icd.d/radeon_icd.json` 遮住 radeon 的 manifest（只在 bwrap 的掛載空間內，系統檔案不變）：`gpu drivers=all reason=no-adapter-radeon vulkan=true`，`[ui] GPU: NVIDIA GeForce RTX 3080 Laptop GPU (DiscreteGpu, Vulkan)`，15 秒播完，結束碼 0。radeon 與 nvidia 都遮住：`vulkan=false`，改用 GL（radeonsi），15 秒播完，結束碼 0 |
| 5 regress | PASS | 改後 `--base <改前的結果>`：`summary pass=16 diff=0`。`play.p95_err_ms=0.6`、`play.dropped_pct=0.00`、`play.nonmono=0`、`audio.diff_ms=+0.00`。改前 `lowload=1`，改後 `lowload=0`（`load_max=16.59`），依決定 79 第 1 點採用 |
| 6 文件 | PASS | `docs/usage.md`、`docs/perf/memory.md` 的 `sttc_lint.mjs`：都是 `0 finding(s)`。clippy 依 platform 的結果：exit 0 |

## 量測的原始數字

量 60 秒，開始前等 5 秒（browse 等 10 秒）。browse 播放的腳本是 `2:key=enter;4:key=enter`。

| 輪 | 情境 | 版本 | `cpu_avg` | `pss_avg` | `gpu_nvidia` | `load_max` | `lowload` |
|---|---|---|---|---|---|---|---|
| 1 | test-play | 改前 | 28.8% | 323 MiB | 65.9 | 9.02 | 0 |
| 1 | test-play | 改後 | 27.8% | 228 MiB | 0.0 | 4.29 | 0 |
| 1 | browse | 改前 | 27.1% | 320 MiB | 66.2 | 21.95 | 0 |
| 1 | browse | 改後 | 27.8% | 220 MiB | 0.0 | 3.76 | 1 |
| 2 | test-play | 改前 | 27.8% | 313 MiB | 64.3 | 4.82 | 0 |
| 2 | test-play | 改後 | 26.8% | 232 MiB | 0.0 | 3.57 | 1 |
| 2 | browse | 改前 | 26.1% | 327 MiB | 66.3 | 3.41 | 1 |
| 2 | browse | 改後 | 27.2% | 231 MiB | 0.0 | 7.25 | 0 |

- 8 次都是 `partial=0`、`samples=60`。
- CPU 的改前與改後比較：同一組內 `lowload` 不一定相同（決定 79 第 4 點）。本任務的 CPU 驗收是「≤ 40%」的門檻，不是改前與改後的比較，所以不重量。

## 說明

- 條件 3、4 的播放：qa 的腳本沒有保存 stdout，所以沒有 `frames:` 行。log 有 `clock started (audio playing)` 與 15 秒後的 `playback over`，結束碼 0。
- 條件 1 的 GL 類別：分類表沒有獨立的 GL 項目，`gpu_mesa` 包含 Mesa 的 Vulkan 與 GL。qa 沒有另外查 `libEGL` 的 mapping，以 PR 內文為準。
- 第 1 輪改前 browse 的 `load_max=21.95`。PSS 不受影響，CPU 是 27.1%，照常採用。

## 原始資料

- 記錄：scratchpad 的 `vk.log`、`vk/m*.txt`（`pss_breakdown.sh` 輸出）、`vk/m*.log`、`vk/user.log`、`vk/noadapter*.log`、`vk/regress-*.log`、`vk/regress-*.txt`。
- 腳本：scratchpad 的 `vk.sh`。
