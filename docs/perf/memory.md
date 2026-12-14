# nfview 記憶體（PSS）組成

任務 TD-PSS-BUDGET（issue #56）。REQ-PLAY-100 的上限是 PSS 平均 300 MiB。本文列出 PSS 的來源，並估計每個減量做法可以省多少。

## 1. 結論

- `test-play`（Sintel 1080p）的 `pss_avg` 是 333 MiB 與 332 MiB，超過 300 MiB。
- 量測期間沒有其他 nfview（`other_nfview=0`）。這 2 個數字就是單獨執行時的 PSS。
- 沒有任何程序共用頁時，PSS 等於 Rss。各類別 Rss 加總是 358 MiB 與 357 MiB，這是上限（第 7 節）。
- 最大的來源是程式自己配置的匿名記憶體（anon），約 107 MiB。
- 第 2 大是沒有用到的 NVIDIA 驅動，約 67 MiB。畫面只用 AMD 內顯（RADV），但 wgpu 列舉 GPU 時載入了全部 Vulkan 驅動，也載入了 GL 後端。
- wgpu 只用 Vulkan 並只載入 radeon 驅動時，`pss_avg` 是 237 MiB 與 238 MiB，Rss 加總是 257 MiB 與 259 MiB。這個做法只改環境變數，省約 95 MiB。上限也低於 300 MiB。
- Widevine CDM 自己的配置區（`[anon:partition_alloc]`）約 53 MiB。本程式不能控制這個部分。

## 2. 量測方法

### 2.1 工具

- `tools/perf/pss_breakdown.sh <pattern> [秒數] -- <指令>`：啟動指令，等 5 秒，再量測。
  - 同時執行 `tools/measure.sh`（DEF-MEASURE 之後的版本），得到 `pss_avg`。
  - 在第 20、40、59 秒讀 `/proc/<pid>/smaps`。把每個 mapping 的 `Pss:` 與 `Rss:` 加到一個類別，再取 3 次的平均。
  - 開始與結束時印出 `other_nfview=`（執行檔名稱是 `nfview` 的其他程序數）與 `other_kwin=`（`kwin_wayland` 程序數）。
  - 結束或出錯時，停止取樣程序與啟動的指令（先送 SIGINT，再等程序結束）。
  - `PSS_DETAIL=1` 另外列出最大的 20 個 mapping。
- 每次量測都用 `tools/lowload.sh --wait 7200 --` 包住。它拿 `nfperf.lock`，等 load 連續 30 秒低於 4 才開始。
- 本文只採用 `lowload=1` 且 `partial=0` 的量測。`lowload=0` 的 3 次量測（radeon 第 2 次 1 次、`mmap_threshold` 2 次）都重量過。
- 第 3、4、5 節 11 次量測的 `pss_breakdown.sh` 原始輸出在 PR #101 的留言。

### 2.2 類別

| 類別 | mapping 名稱 |
|---|---|
| `gpu_nvidia` | `/dev/nvidia*`、`libnvidia-*`、`libGLX_nvidia`、`libEGL_nvidia` |
| `gpu_mesa` | `libLLVM`、`libgallium`、`libvulkan_radeon`、`libEGL_mesa`、`libgbm` 等 |
| `gpu_common` | `/dev/dri/*`、`libvulkan.so`、`libEGL.so`、`libGLdispatch`、`libdrm` |
| `cdm_so` | `libwidevinecdm.so` |
| `cdm_heap` | `[anon:partition_alloc]`（Chromium PartitionAlloc，只有 CDM 使用） |
| `ffmpeg` | `libavcodec`、`libavutil`、`libswresample` 等 |
| `nfview_exe` | `nfview` 執行檔 |
| `so_other` | 其他 `.so` |
| `font` | `*.ttf`、`*.otf`、`*.ttc` |
| `heap` | `[heap]`（glibc 主 arena） |
| `anon` | 沒有名稱的匿名 mapping（glibc 執行緒 arena、大型 malloc、驅動的配置） |
| `stack`、`memfd`、`other` | `[stack]`、`/memfd:*`、其他 |

### 2.3 限制

- 驅動在 anon 裡的配置無法和程式的配置分開。這部分歸在 `anon`。
- 共用 `.so` 的 PSS 會隨其他程序變動。共用同一頁的程序越多，每個程序分到的 PSS 越少。
- 11 次量測的開始與結束都是 `other_nfview=0`、`other_kwin=3`。只有 nfview 使用的 `.so`（`libnvidia-*`、`libwidevinecdm`、`libLLVM`）的 Pss 和 Rss 幾乎相同。
- Pss 比 Rss 小的部分是其他程序也使用的頁：系統函式庫（`so_other`）、KWin 也載入的 Mesa（`gpu_mesa`）與字型。第 7 節列出這部分。
- PR #101 第 1 版的數字不採用。舊腳本用命令列比對 nfview，把包裝腳本也算成其他 nfview。當時其他 agent 的 nfview 也在播放：`cdm_so` 只有 10.3 MiB 與 13.7 MiB，單獨執行時是 20.5 MiB。所以舊的 PSS 偏低。本版全部重量。
- 環境：AMD Radeon（RADV RENOIR）內顯與 NVIDIA RTX 3080 Mobile 都在。nfview 選 AMD 內顯（`LowPower`）。

### 2.4 指令

```
W=/home/foxdie/Projects/netflix-linux-poc/wt/TD-PSS-BUDGET-swe-42/netflix-linux-poc
H=/home/foxdie/Projects/netflix-linux-poc/netflix-linux-poc/tools/headless.sh
B=$W/target/release/nfview
PSS_DETAIL=1 tools/lowload.sh --wait 7200 -- tools/perf/pss_breakdown.sh "^$B test-play" 60 -- $H $B test-play 120
NFVIEW_UI_SCRIPT="2:key=enter;4:key=enter" XDG_CACHE_HOME=<空目錄> PSS_WARMUP=10 PSS_DETAIL=1 \
  tools/lowload.sh --wait 7200 -- tools/perf/pss_breakdown.sh "^$B browse" 60 -- $H $B browse --fake tests/fixtures/browse
```

- pattern 用本 worktree 執行檔的絕對路徑，以免量到其他 agent 的 nfview。
- browse 的腳本在第 2 秒開啟詳細頁，在第 4 秒開始播放。假目錄從書籤位置（第 60 秒）開始播放 Sintel。

## 3. 驗收量測（2 種情境，各 2 次）

`tools/measure.sh` 的輸出與 `tools/lowload.sh` 的 load 紀錄：

| 情境 | `measure.sh` 輸出 | load 紀錄 |
|---|---|---|
| `test-play` 第 1 次 | `cpu_avg=27.8% cpu_max=34.0% pss_avg=333MiB pss_max=336MiB procs=1 secs=60 elapsed=60.1 samples=60 partial=0` | `load_start=3.26 load_end=1.86 load_max=3.26 lowload=1` |
| `test-play` 第 2 次 | `cpu_avg=27.6% cpu_max=33.9% pss_avg=332MiB pss_max=334MiB procs=1 secs=60 elapsed=60.1 samples=60 partial=0` | `load_start=1.42 load_end=1.46 load_max=2.21 lowload=1` |
| browse 播放第 1 次 | `cpu_avg=27.6% cpu_max=46.0% pss_avg=324MiB pss_max=333MiB procs=1 secs=60 elapsed=60.1 samples=60 partial=0` | `load_start=1.66 load_end=0.77 load_max=1.77 lowload=1` |
| browse 播放第 2 次 | `cpu_avg=27.7% cpu_max=48.9% pss_avg=330MiB pss_max=336MiB procs=1 secs=60 elapsed=60.1 samples=60 partial=0` | `load_start=3.04 load_end=1.85 load_max=3.04 lowload=1` |

4 次都是 `other_nfview=0`、`other_kwin=3`。

## 4. 分類結果（MiB，3 次取樣的平均）

| 類別 | test-play 1 | test-play 2 | browse 1 | browse 2 |
|---|---:|---:|---:|---:|
| `gpu_nvidia` | 66.6 | 66.8 | 66.8 | 66.8 |
| `gpu_mesa` | 39.9 | 40.0 | 44.6 | 44.7 |
| `gpu_common` | 0.9 | 0.9 | 0.9 | 0.9 |
| `cdm_so` | 20.5 | 20.5 | 20.5 | 20.5 |
| `cdm_heap` | 52.7 | 52.7 | 21.4 | 26.1 |
| `ffmpeg` | 2.9 | 3.1 | 3.1 | 3.1 |
| `nfview_exe` | 16.3 | 16.4 | 16.6 | 16.6 |
| `so_other` | 7.7 | 7.5 | 7.9 | 7.8 |
| `font` | 0.7 | 0.7 | 2.9 | 2.9 |
| `heap` | 17.1 | 17.1 | 41.2 | 41.2 |
| `anon` | 107.8 | 105.9 | 100.2 | 100.0 |
| `stack` | 0.2 | 0.2 | 0.2 | 0.2 |
| `memfd` | 0.1 | 0.1 | 0.1 | 0.1 |
| `other` | 0.0 | 0.0 | 0.0 | 0.0 |
| Pss 加總 | 333.5 | 331.8 | 326.3 | 330.9 |
| `pss_avg` | 333 | 332 | 324 | 330 |
| 差值 | +0.1% | -0.0% | +0.7% | +0.3% |
| Rss 加總 | 358.1 | 356.7 | 355.2 | 359.7 |

4 次的差值都小於 10%。

### 4.1 browse 和 test-play 的差異

- browse 2 次相差 6 MiB（324 MiB 與 330 MiB）。差在 `cdm_heap`（21.4 MiB 與 26.1 MiB），其他類別相差小於 0.3 MiB。
- 共用 `.so` 的類別在 4 次量測幾乎相同。第 1 版的 65 MiB 差值來自其他 agent 的 nfview，不是程式本身。
- browse 的 `heap` 比 `test-play` 多 24 MiB（海報，第 5 節）。
- browse 的 `cdm_heap` 比 `test-play` 少 27 到 31 MiB（第 6.3 節）。
- browse 的 `gpu_mesa` 多 4.7 MiB。`libvulkan_radeon` 的 Pss 是 8.3 MiB，`test-play` 是 3.6 MiB。

## 5. 對照量測（改變條件看差值）

都是 `lowload=1`、`partial=0`、`other_nfview=0`。`test-play` 的預設值取第 3 節 2 次的平均。

| 條件 | 次數 | `pss_avg` | Rss 加總 | 改變最大的類別 |
|---|---:|---:|---:|---|
| browse 停在首頁，不播放 | 1 | 181 MiB | 206.3 MiB | `anon` 27.9，`cdm_heap` 0，`cdm_so` 0，`heap` 16.8 |
| `test-play`，`WGPU_BACKEND=vulkan` | 1 | 316 MiB | 338.3 MiB | `gpu_mesa` 32.2（`libLLVM` 30.0 → 25.7，`libgallium` 5.8 → 2.5），`heap` 12.9 |
| `test-play`，`WGPU_BACKEND=vulkan`、`VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/radeon_icd.json` | 2 | 237、238 MiB | 257.3、258.8 MiB | `gpu_nvidia` 0，`gpu_mesa` 29.5，`heap` 7.3、7.4 |
| `test-play`，`NFVIEW_NO_AUDIO=1` | 1 | 319 MiB | 342.5 MiB | `anon` 101.8，`ffmpeg` 0.8，`so_other` 5.8 |
| `test-play`，`GLIBC_TUNABLES=glibc.malloc.mmap_threshold=1048576` | 1 | 318 MiB | 342.3 MiB | `anon` 97.0，`heap` 14.3，`cpu_avg` 33.0% |
| `test-play`，`GLIBC_TUNABLES=glibc.malloc.arena_max=2` | 1 | 328 MiB | 353.3 MiB | `anon` 79.8，`heap` 42.3 |

由差值得到的估計：

- 播放本身的 `anon` 約 79 MiB。來源是 `test-play` 的 106.9 MiB 減去 browse 首頁的 27.9 MiB。
- 音訊管線約 10 MiB：`anon` 5.1、`ffmpeg` 2.2、`so_other` 1.8（ALSA、PipeWire）、`heap` 1.0。來源是 `NFVIEW_NO_AUDIO=1` 的差值。
- wgpu 的 GL 後端約 16 MiB（`pss_avg` 332.5 → 316）。`gpu_mesa` 少 7.8 MiB，`heap` 少 4.2 MiB。
- NVIDIA 驅動在 `[heap]` 裡約 5.6 MiB。只用 Vulkan 時，只載入 radeon 驅動讓 `heap` 從 12.9 降到 7.3、7.4。
- browse 的海報與頁面在 `[heap]` 裡約 24 MiB。browse 播放的 `heap` 是 41.2，`test-play` 是 17.1。首頁與詳細頁載入 21 張 665×375 的海報。每張解碼成 RGBA 是 997,500 bytes，合計約 20 MiB。
- glibc 的設定不能減少程式配置的總量。
  - `arena_max=2` 時，`anon` 與 `heap` 的合計是 122.1 MiB，預設是 124.0 MiB。
  - `mmap_threshold` 時，合計少 12.7 MiB，但 `cpu_avg` 多 5.3 個百分點（27.7% → 33.0%）。

### 5.1 播放 anon（約 79 MiB）的組成估計

| 項目 | 估計 | 依據 |
|---|---:|---|
| 解碼後的畫面佇列 | 18.0 MiB | 最多 8 張（REQ-PLAY-103）。1920×818 I420 一張是 2,355,840 bytes。 |
| 影片 fragment 緩衝 | 8 到 23 MiB | `FRAG_CHAN` 2 個、CDM 執行緒 1 個、下載中 1 個。每個 fragment 4 秒，大小 2 到 6 MB。 |
| 音訊管線 | 5 MiB | `NFVIEW_NO_AUDIO=1` 時 `anon` 的差值 |
| 其他 | 33 到 48 MiB | 解密的樣本複本、wgpu 上傳緩衝、glibc 的空閒區。沒有 allocator 統計就無法再分。 |

## 6. 前 5 大來源與減量做法

`test-play` 2 次的平均：

| 名次 | 來源 | 平均 |
|---|---|---:|
| 1 | `anon`（程式配置） | 106.9 MiB |
| 2 | `gpu_nvidia`（沒有用到的 NVIDIA 驅動） | 66.7 MiB |
| 3 | `cdm_heap`（CDM 的 PartitionAlloc） | 52.7 MiB |
| 4 | `gpu_mesa`（`libLLVM`、`libgallium`、RADV） | 40.0 MiB |
| 5 | `cdm_so`（`libwidevinecdm.so`） | 20.5 MiB |

`cdm_so` 不能減。所以第 6、7 名的 `heap`（17.1 MiB）與 `nfview_exe`（16.4 MiB）也列出做法。

### 6.1 `anon`（107 MiB）

| 做法 | 預估節省 | 風險 |
|---|---:|---|
| 畫面佇列從 8 張減到 4 張（`FRAME_CHAN` 6 → 2） | 9 MiB | 負載高時容易掉格。要重新驗證 REQ-PLAY-103 與同步誤差。 |
| `FRAG_CHAN` 從 2 減到 1 | 2 到 6 MiB | 網路慢時容易停頓。 |
| CDM 執行緒直接讀 `FragBuf`，不複製每個樣本（`FragBuf::get` 的 `to_vec`） | 小於 1 MiB（暫時配置） | 鎖的時間變長，下載執行緒要等。 |
| 用 allocator 統計找出「其他」的 33 到 48 MiB | 還不能估計 | 要改程式加計數。必須先取得 lead 同意。 |
| `GLIBC_TUNABLES=glibc.malloc.mmap_threshold=1048576` | 13 MiB（量測 1 次） | `cpu_avg` 多 5.3 個百分點。CPU 上限是 40%。 |

### 6.2 `gpu_nvidia`（67 MiB）

| 做法 | 預估節省 | 風險 |
|---|---:|---|
| wgpu 只用 Vulkan，並只載入選到的 GPU 的 Vulkan 驅動。例如啟動前設定 `WGPU_BACKEND=vulkan` 與 `VK_ICD_FILENAMES` 或 `VK_LOADER_DRIVERS_SELECT`。 | 95 MiB（量測 2 次：332.5 → 237、238 MiB）。其中 GL 後端約 16 MiB（6.4），NVIDIA 驅動約 79 MiB（含 `heap` 5.6 MiB）。 | 驅動清單和機器有關。選錯驅動時沒有 GPU 可用，或改用軟體繪圖。使用者已設定這些變數時，程式不可蓋掉。NVIDIA 驅動的部分只對雙 GPU 的機器有效。 |

### 6.3 `cdm_heap`（53 MiB）

| 做法 | 預估節省 | 風險 |
|---|---:|---|
| 不能直接減。這是 CDM 內部的配置，大小約 2.6 MiB 一塊，共約 20 塊，推測是解碼器的畫面池。 | 0 | 改 CDM 違反硬界線。 |
| 查 browse 播放只有 21 到 26 MiB 的原因。browse 從第 60 秒開始播放，`test-play` 從 0 秒開始。內容不同可能改變解碼器的畫面池。 | 最多 31 MiB（還沒有確認） | 如果原因是內容，程式不能控制。 |

### 6.4 `gpu_mesa`（40 MiB）

| 做法 | 預估節省 | 風險 |
|---|---:|---|
| wgpu 只用 Vulkan 後端（`WGPU_BACKEND=vulkan`，或程式設定 `Backends::VULKAN`） | 16 MiB（量測 1 次：`gpu_mesa` 少 7.8 MiB，`heap` 少 4.2 MiB） | 沒有 Vulkan 的機器不能改用 GL。 |
| `libLLVM`（Vulkan 時 25.7 MiB）不能去掉。RADV 連結了 `libLLVM`。 | 0 | 無 |

- 使用者的機器上只有 1 個 nfview。只有 nfview 使用的 `.so` 沒有其他程序分攤。
- 本文的量測也只有 1 個 nfview，所以這些 `.so` 的數字已經是使用者機器上的值。例如 `libLLVM` 的 Pss 是 30,737 KiB，Rss 是 30,780 KiB。KWin 也在執行，但幾乎沒有分攤 `libLLVM`。
- KWin 分攤的是 `libgallium` 與 `libvulkan_radeon` 的一部分。`gpu_mesa` 的 Rss 比 Pss 多 5.5 MiB。使用者桌面不用 Mesa 時（例如只用 NVIDIA 顯示），這 5.5 MiB 也算到 nfview，PSS 會比本文大。

### 6.5 `cdm_so`（20.5 MiB）

| 做法 | 預估節省 | 風險 |
|---|---:|---|
| 不能減。這是 CDM 的程式碼頁。CDM 只在播放時載入（首頁的 `cdm_so` 是 0）。 | 0 | 改 CDM 違反硬界線。 |

### 6.6 `heap`（17 MiB）與 `nfview_exe`（16.4 MiB）

| 做法 | 預估節省 | 風險 |
|---|---:|---|
| `heap`：做法和 6.2 相同（只用 Vulkan，不載入 NVIDIA 驅動） | 10 MiB（已含在 6.2） | 同 6.2 |
| `nfview_exe`：release 設定改成 `opt-level = "s"`、`lto = true`、`codegen-units = 1` | 小於 5 MiB（還沒有量測） | 解碼和繪圖的 CPU 可能增加。build 時間變長。 |

## 7. 單獨執行時 PSS 的上限估計

使用者的機器上只有 1 個 nfview。本文的量測也是 `other_nfview=0`。沒有任何程序共用頁時，每個 mapping 的 PSS 等於 Rss。所以 Rss 加總是單獨執行時 PSS 的上限。

`test-play` 第 1 次，Rss 比 Pss 多 0.3 MiB 以上的類別（MiB）：

| 類別 | Pss | Rss | Rss − Pss | 共用的程序 |
|---|---:|---:|---:|---|
| `so_other` | 7.7 | 23.3 | 15.6 | 系統函式庫（libc、libstdc++、PipeWire 等），所有桌面程式都載入 |
| `gpu_mesa` | 39.9 | 45.4 | 5.5 | KWin 也載入的 `libgallium`、`libvulkan_radeon` |
| `font` | 0.7 | 2.4 | 1.7 | 使用同一個字型的程式 |
| `gpu_nvidia` | 66.6 | 67.2 | 0.6 | 其他使用 NVIDIA 驅動的程式 |
| `gpu_common` | 0.9 | 1.3 | 0.4 | KWin 等 |
| `other` | 0.0 | 0.4 | 0.4 | 系統檔案 |
| `ffmpeg` | 2.9 | 3.2 | 0.3 | 其他使用 libav 的程式 |
| 全部類別的加總 | 333.5 | 358.1 | 24.6 | |

上限與 300 MiB 的比較：

| 設定 | `pss_avg`（量測） | Rss 加總（上限） | 和 300 MiB 比 |
|---|---|---|---|
| 預設（`test-play`） | 333、332 MiB | 358.1、356.7 MiB | 下限與上限都超過 |
| 預設（browse 播放） | 324、330 MiB | 355.2、359.7 MiB | 下限與上限都超過 |
| 只用 Vulkan，只載入 radeon 驅動 | 237、238 MiB | 257.3、258.8 MiB | 上限也低於 300 MiB，餘裕 41 MiB |

- 系統函式庫在任何桌面都和其他程式共用。所以實際的 PSS 比較接近量測值，不會接近上限。
- 第 6.2 節的做法在不共用任何頁的最差情況也符合 300 MiB。

## 8. 建議順序

1. 6.2：wgpu 只用 Vulkan，並只載入選到的 GPU 的驅動。量測值省 95 MiB，上限也低於 300 MiB。
2. 6.1：畫面佇列減到 4 張。省 9 MiB，風險可以用現有的同步測試檢查。
3. 6.3：查 browse 播放時 `cdm_heap` 比較小的原因。
4. 6.1：加 allocator 統計，分出「其他」的 33 到 48 MiB。這一項必須先取得 lead 同意。
