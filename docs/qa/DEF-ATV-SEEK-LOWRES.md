# DEF-ATV-SEEK-LOWRES 實測（qa）

- 對象：issue #1155，PR #1171（main fb898ff2）。
- 執行檔：fb898ff2 的 release build（`git archive` 取出後建置）。
- release regress：platform-merge 回報 pass=16、diff=0、load_max=3.44，和 main 相同。
- 依據：issue #1155 驗收 3。Apple TV 租約是 lead 預先同意的 1 次。
- 播放用 `tools/headless.sh`，聲音送到 nfnull。

## 1. 結果

驗收 3 不通過。依 lead 的條件，停止，不重試。

| 條件 | log | 結果 |
|---|---|---|
| 有 `seek lowres: key of the low-resolution file usable (playlist)` | 沒有這行。開始時是 `seek lowres=off reason=notrack`，2 次 seek 也都是 `reason=notrack` | 不通過 |
| seek 後第 1 段是低解析度，之後換回主檔 | 2 次 seek 都用主檔（`video decoder 862x466 (main file, generation 1)`） | 不通過 |
| `decode_errors=0`，`license released`，結束碼 0 | `decode_errors=0`，`license released`，exit 0 | 通過 |

## 2. 步驟

- 租約：13:51 領，13:52 歸還。
- 片子：禁谷，從頭開始。
- UI script：t=3 `seek=30`，t=23 `seek=300`，t=40 結束。

## 3. log 摘要

- 主檔：`video 862x466 hdcp=NONE`。master 有 99 個 variant，加密是 cbcs。
- 開始時：`seek lowres=off reason=notrack`。這行在 license 之前，所以沒有做 key 的檢查。
- seek 30 s：`seek lowres=off reason=notrack generation 1`，`first_pts=30.030`，`frame_ms=173`。
- seek 300 s：`seek lowres=off reason=notrack generation 2`，`first_pts=300.008`，`frame_ms=424`。
- `shown=905 dropped=0`，span 38.89 s。`max|err|=13.0ms`。

## 4. 原因（推測，給 triage 與 lead）

- `notrack` 的意思是：沒有比主檔低的影片 variant 可以當低解析度檔，所以不到 key 的判斷。
- 主檔已經是 862x466。這次以前的 Apple TV log 也都相同：
  - 禁谷是 862x466。
  - 繼續觀看列的集是 864x432。
  - 2 部片都是 `reason=notrack`，沒有 1 次是 `reason=nokey`。
- 所以 #1155 改的 key 判斷，在目前的 Apple TV 播放不會執行。驗收 3 要的 log 也不會出現。
- 為什麼沒有較低的 variant，還沒有查。可能是 variant 的篩選（例如 `hdcp=NONE`）只留下 1 種高度，也可能是程式用別的條件排除了較低的 variant。這要 triage 看程式與 master 的 variant 清單。

## 5. 結論

- PR #1171 的改動沒有造成播放問題：seek 正常，`dropped=0`，license 已釋放，沒有 E123。
- 但驗收 3 要看的 log 沒有出現，原因是 `notrack`，不是 `nokey`。
- 下一步由 triage 與 lead 決定：
  1. 改驗收 3。
  2. 或先查 Apple TV 為什麼沒有較低的 variant。
