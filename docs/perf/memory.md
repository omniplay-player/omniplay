# nfview 記憶體（PSS）組成

任務 TD-PSS-BUDGET（issue #56）。REQ-PLAY-100 的上限是 PSS 平均 300 MiB。本文列出 PSS 的來源，並估計每個減量做法可以省多少。

## 1. 結論

- `test-play`（Sintel 1080p）的 `pss_avg` 是 313 MiB 與 304 MiB，超過 300 MiB。
- 最大的來源是程式自己配置的匿名記憶體（anon），約 107 MiB。
- 第 2 大是沒有用到的 NVIDIA 驅動，約 61 MiB。畫面只用 AMD 內顯（RADV），但 wgpu 列舉 GPU 時載入了全部 Vulkan 驅動。
- 只載入 radeon 驅動時，`pss_avg` 是 242 MiB。這個做法只改環境變數，省約 67 MiB。
- Widevine CDM 自己的配置區（`[anon:partition_alloc]`）約 51 MiB。本程式不能控制這個部分。

## 2. 量測方法

### 2.1 工具

- `tools/perf/pss_breakdown.sh <pattern> [秒數] -- <指令>`：啟動指令，等 5 秒，再量測。
  - 同時執行 `tools/measure.sh`（DEF-MEASURE 之後的版本），得到 `pss_avg`。
  - 在第 20、40、59 秒讀 `/proc/<pid>/smaps`，把每個 mapping 的 `Pss:` 加到一個類別，再取 3 次的平均。
  - `PSS_DETAIL=1` 另外列出最大的 20 個 mapping。
- 每次量測都用 `tools/lowload.sh --wait 7200 --` 包住。它拿 `nfperf.lock`，等 load 連續 30 秒低於 4 才開始。
- 本文只採用 `lowload=1` 且 `partial=0` 的量測。`lowload=0` 的量測都重量過。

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
- 共用 `.so` 的 PSS 會隨其他程序變動。量測期間有 5 到 6 個其他 agent 的 nfview 在執行（`other_nfview=5` 或 `6`）。共用同一個 `.so` 的程序越多，每個程序分到的 PSS 越少。因此 `gpu_nvidia`、`gpu_mesa`、`cdm_so` 在不同次量測可以差 2 倍。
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
| `test-play` 第 1 次 | `cpu_avg=28.4% cpu_max=35.0% pss_avg=313MiB pss_max=316MiB procs=1 secs=60 elapsed=60.1 samples=60 partial=0` | `load_start=3.01 load_end=3.07 load_max=3.69 lowload=1` |
| `test-play` 第 2 次 | `cpu_avg=27.4% cpu_max=34.0% pss_avg=304MiB pss_max=330MiB procs=1 secs=60 elapsed=60.1 samples=60 partial=0` | `load_start=1.69 load_end=3.00 load_max=3.00 lowload=1` |
| browse 播放第 1 次 | `cpu_avg=27.1% cpu_max=48.2% pss_avg=333MiB pss_max=339MiB procs=1 secs=60 elapsed=60.1 samples=60 partial=0` | `load_start=1.81 load_end=1.32 load_max=1.88 lowload=1` |
| browse 播放第 2 次 | `cpu_avg=27.5% cpu_max=49.9% pss_avg=268MiB pss_max=317MiB procs=1 secs=60 elapsed=60.1 samples=60 partial=0` | `load_start=3.57 load_end=3.72 load_max=3.87 lowload=1` |

## 4. 分類結果（MiB，3 次取樣的平均）

| 類別 | test-play 1 | test-play 2 | browse 1 | browse 2 |
|---|---:|---:|---:|---:|
| `gpu_nvidia` | 65.9 | 56.9 | 67.1 | 35.8 |
| `gpu_mesa` | 38.1 | 32.4 | 49.1 | 26.0 |
| `gpu_common` | 0.9 | 0.8 | 0.9 | 0.5 |
| `cdm_so` | 10.3 | 13.7 | 20.5 | 6.9 |
| `cdm_heap` | 49.4 | 53.5 | 26.3 | 27.0 |
| `ffmpeg` | 1.9 | 2.3 | 3.1 | 1.6 |
| `nfview_exe` | 16.5 | 16.4 | 15.8 | 15.8 |
| `so_other` | 5.0 | 5.1 | 6.5 | 4.6 |
| `font` | 0.5 | 0.4 | 4.8 | 1.3 |
| `heap` | 17.1 | 17.1 | 41.2 | 41.2 |
| `anon` | 107.9 | 106.5 | 99.3 | 100.0 |
| `stack` | 0.2 | 0.2 | 0.2 | 0.2 |
| `memfd` | 0.1 | 0.1 | 0.1 | 0.1 |
| `other` | 0.0 | 0.0 | 0.0 | 0.0 |
| 加總 | 313.8 | 305.3 | 334.9 | 260.9 |
| `pss_avg` | 313 | 304 | 333 | 268 |
| 差值 | +0.2% | +0.4% | +0.6% | -2.6% |

4 次的差值都小於 10%。

### 4.1 browse 2 次相差 65 MiB 的原因

- 第 2 次的 `gpu_nvidia`、`gpu_mesa`、`cdm_so` 少了 68 MiB。量測期間多了 1 個其他 nfview（`other_nfview=6`），共用頁分給更多程序。
- 程式自己的部分（`anon`、`heap`、`cdm_heap`）2 次只差 1.4 MiB。

## 5. 對照量測（改變條件看差值）

每項量 1 次，都是 `lowload=1`、`partial=0`。

| 條件 | `pss_avg` | 改變最大的類別 |
|---|---:|---|
| browse 停在首頁，不播放 | 130 MiB | `anon` 28.3，`cdm_heap` 0，`heap` 16.8 |
| `test-play`，`WGPU_BACKEND=vulkan` | 313 MiB | `gpu_mesa` 33.0（`libgallium` 7.1 → 2.7） |
| `test-play`，`WGPU_BACKEND=vulkan`、`VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/radeon_icd.json` | 242 MiB | `gpu_nvidia` 0，`heap` 7.3 |
| `test-play`，`NFVIEW_NO_AUDIO=1` | 330 MiB | `anon` 103.6 |
| `test-play`，`GLIBC_TUNABLES=glibc.malloc.mmap_threshold=1048576` | 323 MiB | `anon` 97.0，`heap` 14.3，`cpu_avg` 33.6% |
| `test-play`，`GLIBC_TUNABLES=glibc.malloc.arena_max=2` | 339 MiB | `anon` 79.7，`heap` 44.5 |

由差值得到的估計：

- 播放本身的 `anon` 約 79 MiB。來源是 `test-play` 的 107 MiB 減去 browse 首頁的 28 MiB。
- 音訊管線的 `anon` 約 3 MiB。來源是 `NFVIEW_NO_AUDIO=1` 的差值。
- NVIDIA 驅動在 `[heap]` 裡約 10 MiB。只載入 radeon 驅動時，`heap` 從 17.1 降到 7.3。
- browse 的海報與頁面在 `[heap]` 裡約 24 MiB。browse 播放的 `heap` 是 41.2，`test-play` 是 17.1。首頁與詳細頁載入 21 張 665×375 的海報。每張解碼成 RGBA 是 997,500 bytes，合計約 20 MiB。
- glibc 的設定不能減少程式配置的總量。
  - `arena_max=2` 時，`anon` 與 `heap` 的合計和預設相同（124.2 與 124.3 MiB）。
  - `mmap_threshold` 時，合計少 13 MiB，但 `cpu_avg` 多約 6 個百分點。

### 5.1 播放 anon（約 79 MiB）的組成估計

| 項目 | 估計 | 依據 |
|---|---:|---|
| 解碼後的畫面佇列 | 18.0 MiB | 最多 8 張（REQ-PLAY-103）。1920×818 I420 一張是 2,355,840 bytes。 |
| 影片 fragment 緩衝 | 8 到 23 MiB | `FRAG_CHAN` 2 個、CDM 執行緒 1 個、下載中 1 個。每個 fragment 4 秒，大小 2 到 6 MB。 |
| 音訊管線 | 3 MiB | `NFVIEW_NO_AUDIO=1` 的差值 |
| 其他 | 35 到 50 MiB | 解密的樣本複本、wgpu 上傳緩衝、glibc 的空閒區。沒有 allocator 統計就無法再分。 |

## 6. 前 5 大來源與減量做法

`test-play` 2 次的平均：

| 名次 | 來源 | 平均 |
|---|---|---:|
| 1 | `anon`（程式配置） | 107.2 MiB |
| 2 | `gpu_nvidia`（沒有用到的 NVIDIA 驅動） | 61.4 MiB |
| 3 | `cdm_heap`（CDM 的 PartitionAlloc） | 51.5 MiB |
| 4 | `gpu_mesa`（`libLLVM`、`libgallium`、RADV） | 35.3 MiB |
| 5 | `heap`（glibc 主 arena） | 17.1 MiB |

`nfview_exe`（16.5 MiB）和第 5 名差 0.6 MiB，所以也列出做法。

### 6.1 `anon`（107 MiB）

| 做法 | 預估節省 | 風險 |
|---|---:|---|
| 畫面佇列從 8 張減到 4 張（`FRAME_CHAN` 6 → 2） | 9 MiB | 負載高時容易掉格。要重新驗證 REQ-PLAY-103 與同步誤差。 |
| `FRAG_CHAN` 從 2 減到 1 | 2 到 6 MiB | 網路慢時容易停頓。 |
| CDM 執行緒直接讀 `FragBuf`，不複製每個樣本（`FragBuf::get` 的 `to_vec`） | 小於 1 MiB（暫時配置） | 鎖的時間變長，下載執行緒要等。 |
| 用 allocator 統計找出「其他」的 35 到 50 MiB | 還不能估計 | 要改程式加計數。必須先取得 lead 同意。 |
| `GLIBC_TUNABLES=glibc.malloc.mmap_threshold=1048576` | 13 MiB（量測值） | `cpu_avg` 多約 6 個百分點。CPU 上限是 40%。 |

### 6.2 `gpu_nvidia`（61 MiB）

| 做法 | 預估節省 | 風險 |
|---|---:|---|
| 只載入選到的 GPU 的 Vulkan 驅動。例如啟動前設定 `VK_ICD_FILENAMES` 或 `VK_LOADER_DRIVERS_SELECT`。 | 67 MiB（量測值：313、304 → 242 MiB，另含 `heap` 少 10 MiB） | 驅動清單和機器有關。選錯驅動時沒有 GPU 可用，或改用軟體繪圖。使用者已設定這些變數時，程式不可蓋掉。只有雙 GPU 的機器有效。 |

### 6.3 `cdm_heap`（51 MiB）

| 做法 | 預估節省 | 風險 |
|---|---:|---|
| 不能直接減。這是 CDM 內部的配置，大小約 2.6 MiB 一塊，共約 20 塊，推測是解碼器的畫面池。 | 0 | 改 CDM 違反硬界線。 |
| 查 browse 播放只有 27 MiB 的原因。browse 從第 60 秒開始播放，`test-play` 從 0 秒開始。內容不同可能改變解碼器的畫面池。 | 最多 24 MiB（還沒有確認） | 如果原因是內容，程式不能控制。 |

### 6.4 `gpu_mesa`（35 MiB）

| 做法 | 預估節省 | 風險 |
|---|---:|---|
| wgpu 只用 Vulkan 後端（`WGPU_BACKEND=vulkan`，或程式設定 `Backends::VULKAN`） | 4 MiB（量測值：`libgallium` 7.1 → 2.7） | 沒有 Vulkan 的機器不能改用 GL。 |
| `libLLVM`（26 到 31 MiB）不能去掉。RADV 連結了 `libLLVM`。 | 0 | 無 |

在使用者桌面上，KWin 也載入 Mesa 與 `libLLVM`。共用頁分給更多程序，所以實際的 PSS 比本文的數字小。

### 6.5 `heap`（17 MiB）與 `nfview_exe`（16.5 MiB）

| 做法 | 預估節省 | 風險 |
|---|---:|---|
| `heap`：做法和 6.2 相同（不載入 NVIDIA 驅動） | 10 MiB（已含在 6.2） | 同 6.2 |
| `nfview_exe`：release 設定改成 `opt-level = "s"`、`lto = true`、`codegen-units = 1` | 小於 5 MiB（還沒有量測） | 解碼和繪圖的 CPU 可能增加。build 時間變長。 |

## 7. 建議順序

1. 6.2：只載入選到的 GPU 的驅動。量測值省 67 MiB，可以讓 PSS 低於 300 MiB。
2. 6.1：畫面佇列減到 4 張。省 9 MiB，風險可以用現有的同步測試檢查。
3. 6.3：查 browse 播放時 `cdm_heap` 比較小的原因。
4. 6.1：加 allocator 統計，分出「其他」的 35 到 50 MiB。這一項必須先取得 lead 同意。
