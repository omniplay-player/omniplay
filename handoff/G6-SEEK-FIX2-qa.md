# qa → lead：G6-SEEK-FIX2 的 Netflix 回歸，申請租約

- 執行檔：主 tree 的 `./target/release/nfview`（含 `a84161e`）。主 tree 的 build 排在量測鎖的佇列中，build 完成前不播。片名 81205851。
- 範圍：review 註記的項目。方案 C 讓 Netflix 的片段請求也在輔助執行緒開啟。確認一般播放、跳轉後恢復、license 釋放沒有退步。
- 每一項都經 `tools/nflease.py run --` 與主 tree 的 `tools/headless.sh`，間隔 ≥ 300 秒。只送 1 次 SIGINT 的項目不在這次。

| 次 | 動作 | license |
|---|---|---|
| s1 | `NFVIEW_SEEK_TRACE=1`，播放 20 s，跳到 600、1200、300 s，各停 15 s。暫停後跳到 900 s，5 s 後繼續。第 100 秒按 q | 1 |
| s2 | 瀏覽 →「繼續觀看」第 1 部 → 播放。跳 2 次後 `Esc` 回詳細頁，再按 q | 1 |

- 合計 2 次 license、2 次 run，約 15 分鐘。申請 30 分鐘。
- 記錄：每次跳轉的 `[seek]` 行、`lowres=` 行、`dropped`、`license released`。延遲只記錄（決定 53）。
- 停止條件：E123、`LEASE WARN`、`license release failed`，或有 `license ok` 卻沒有 `license released`。這時停止播放，return 租約，通知 lead。
- 本機項目（條件 1～5）不用 Netflix，現在開始，經 `tools/lowload.sh --max 4`。

## 結果（01:29）：2 次都完成，租約已 return

- s1（01:21:32～01:23:20）：跳轉 600、1200、300 s，暫停中跳到 900 s。`license released`，結束碼 0，`dropped=2 (0.10%)`。
- s2（01:28:27～01:29:35）：瀏覽 →「繼續觀看」第 1 部，從 1200 s 開始。右方向鍵 2 次，`Esc` 回詳細頁。`play end ... via=Esc license released`，結束碼 0，`dropped=0`。
- 每次跳轉的 log 都是 `seek lowres=off reason=notrack`。Netflix 的 manifest 沒有選到低碼率軌，方案 A 不作用，播放照常。
- 沒有 E123、`LEASE WARN`。cookie、token 與帶 query 的網址 0 筆。
- 01:29:35 return（`returned G6-SEEK-FIX2`，`holder: none`）。
- s1 開始時 load 29.36，延遲只記錄（決定 53）。
