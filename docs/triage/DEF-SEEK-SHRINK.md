# DEF-SEEK-SHRINK：播放中快轉，畫面先變窄再恢復

- 日期：2026-12-19
- 交接單：`wt/lead-build/triage-seek-shrink.md`（含使用者補充：Netflix，視窗與全螢幕都會）
- 範圍：使用者的 build 5b5b68b2。讀使用者 pane 的 log（過濾後），讀程式，用 Sintel 與 `tools/headless.sh` 重現。沒有送 Netflix 或 Disney+ 的請求，沒有讀登入資料。

## 1. 結論

- **根因：跳轉後的低解析度片段照像素大小畫，沒有照影片的顯示比例畫。**
  - 跳轉後的第 1 個片段來自 480p 檔（plan A，決定 64，`src/engine.rs` 32～38 行）。使用者這部片的 480p 檔解碼後是 720×480，主檔是 1920×1080。
  - `src/video_out.rs` 193～211 行：`video_rect` 用貼圖的像素寬高（`Planes::width`、`height`）算 `fit_rect`。
  - 720×480 的比例是 3:2（1.5），1920×1080 是 16:9（1.78）。畫面高度不變，寬度少 15.6%，左右多出黑邊。
  - 主檔的片段回來後，貼圖換回 1920×1080，畫面恢復寬度。
- **[推論]** Netflix 的 720×480 檔是非正方形像素（變形）的 16:9 畫面。依據：同一部片的主檔是 16:9，使用者看到的是「縮一下再延展回來」，不是畫面內容改變。omniplay 沒有讀像素比例（manifest、`pasp` 或 SPS 的 VUI），所以照 3:2 畫。
- 視窗與全螢幕都會發生，和使用者補充相同：`fit_rect` 在 2 種模式用同一個算法。
- 交接單中的其他猜測：
  - ABR 從低位元率開始：不是。omniplay 不做 ABR，低解析度片段是 plan A 固定的行為。
  - 跳轉時清掉貼圖：不是。貼圖只在像素大小改變時重建（`src/video_out.rs` 144 行），重建後立刻畫新的畫面。
  - DAR 或 SAR 暫時沒有值：方向對。omniplay 從來沒有讀 SAR，主檔是正方形像素才沒有問題。

## 2. 證據

### 使用者的 log（pane `w1A:pBV`，過濾後）

| 項目 | 結果 |
|---|---|
| 影片檔 | `[nfsource] video streams: h264 heights [480, 1080], chosen 1080` |
| 跳轉次數 | 44 次 `seek via=`，44 次 `seek lowres=on` |
| 解碼尺寸 | `[video]` 行：1920x1080 28 次，720x480 27 次 |
| 換回主檔的時間 | `seek lowres end` 27 次，在跳轉後 441～2096 ms，中位數 1016 ms |
| 顯示模式 | 視窗（`size=1920x1022`）與全螢幕（`fullscreen=true via=F`）時都有跳轉 |

- 低解析度的畫面從第 1 個畫面（跳轉後約 250～340 ms）顯示到 `lowres end`。這段時間的畫面是窄的，和使用者說的「過一下子就延展回來」相符。

### 畫面大小（`fit_rect` 的計算）

| 可用區域 | 1920×1080 的畫面 | 720×480 的畫面 | 寬度變化 |
|---|---|---|---|
| 視窗 1920×1022 | 1817×1022 | 1533×1022 | -15.6% |
| 全螢幕 1920×1080 | 1920×1080 | 1620×1080 | -15.6% |
| 視窗 1280×720 | 1280×720 | 1080×720 | -15.6% |

### Sintel 重現

- `tools/headless.sh` 加 `test-play`，`NFVIEW_UI_SCRIPT` 送 2 次右鍵，前後截圖。暫時的 HOME 與 XDG 變數。
- log：`seek lowres: 854x364 file for the first fragment after a seek (main 1920x818)`。2 次跳轉都 `lowres=on`，之後換回主檔。
- Sintel 的 480p 檔是 854×364，比例 2.346，主檔是 2.347。2 個檔的比例相同，所以畫面不會變窄。**Sintel 重現不了這個問題**，只能證明跳轉流程和 Netflix 相同。
- 目前沒有比例不同的公開測試檔。驗收改用單元測試與 qa 的 Netflix 實測（第 3 節）。

## 3. 修正交接單（交 lead 派工）

**做法：** 畫面的矩形用主檔的顯示尺寸計算，不用目前貼圖的像素尺寸。低解析度片段的貼圖拉伸到同一個矩形內。2 個檔是同一部片，顯示比例相同。

**Scope：** `src/video_out.rs`，`src/ui.rs`（設定顯示尺寸），`src/engine.rs`（提供主檔的尺寸）。

**步驟：**

1. `Engine` 提供主檔的顯示尺寸，例如 `display_size() -> (u32, u32)`，值是主檔 `mp4::VideoInfo` 的寬高（Netflix 是 1920×1080）。
2. `VideoOut` 加 `display: Option<(u32, u32)>`。`video_rect` 有這個值時用它算 `fit_rect`，沒有時照舊用貼圖的寬高。
3. 播放器開始時，把 `Engine` 的顯示尺寸設給 `VideoOut`。字幕用同一個 `video_rect`，不用另外改。
4. `NFVIEW_UI_LAYOUT=1` 時，`video_rect` 改變就印 1 行，例如 `[ui] layout video rect=<x>,<y>,<w>,<h> tex=<w>x<h>`，方便驗收。
5. 主檔本身也是非正方形像素時，這個做法不夠，要讀 `pasp` 或 SPS 的 VUI。目前 Netflix 與 Sintel 的主檔都是正方形像素，所以這一點只寫在程式的註解中，不在本任務做。

**驗收：**

- 單元測試：`display` 是 1920×1080、貼圖是 720×480，`video_rect` 的比例是 16:9（誤差 ≤ 0.5%）。沒有 `display` 時，結果和現在相同。
- `tools/headless.sh` 加 Sintel，`NFVIEW_UI_LAYOUT=1`，跳轉 2 次：`[ui] layout video` 的 `rect` 在跳轉前後相同，`tex` 有 854x364 與 1920x818 2 種。
- qa 的 Netflix 實測（lead 安排租約）：
  - 視窗與全螢幕各跳轉 5 次（右鍵）。
  - 每次有 `seek lowres=on`，`[ui] layout video` 的 `rect` 都不變。
  - 跳轉後 0.4 秒截圖，畫面寬度和跳轉前相同。

**測試指令：** `cargo test --release --lib video_out::tests`

## 4. 不改的部分

- plan A 本身（跳轉後先用 480p 片段）不改。它讓第 1 個畫面較快出現（決定 64）。
- 換回主檔的時間（中位數約 1 秒）不在本缺陷的範圍。
