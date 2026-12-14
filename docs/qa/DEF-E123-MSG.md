# qa 報告：DEF-E123-MSG

- **Issue：** issue #79（合併 `1ed6760`）
- **版本：** main `bf4edb3`（主 tree 執行檔 15:42:49 build，含 `1ed6760`）
- **日期：** 2026-12-14
- **執行環境：** 主 tree 的 `tools/headless.sh`，`--fake`，`NFVIEW_FAKE_E123=1`。不連 Netflix。
- **結論：** PASS。

## 結果

| 項目 | 結果 | 證據 |
|---|---|---|
| 新訊息 | PASS | play 與 browse 都印出 `同時播放的名額已滿（E123），無法播放。請停止其他裝置上的播放，再按「重試」。名額可能要幾分鐘才會釋放。仍然顯示這則訊息時，請再按一次「重試」。` |
| 舊訊息已移除 | PASS | `rg '等 2 分鐘' src docs/usage.md`：0 個檔案 |
| 畫面 | PASS | browse 內的 E123 畫面截圖（程式內截圖）：訊息分 2 行顯示，下方有 `重試（7 秒）` 與 `返回（Esc）` 按鈕。沒有服務名稱與紅色 |
| play 重試 | PASS | 第 3 秒按 Enter：`armed: runs in 5.5s (10 s gap)`，8.48 s `retry after E123 (attempt 2)`，`playing after retry (attempt 2) start_ms=638`。第 25 秒按 q，結束碼 0 |
| play 按 Esc | PASS | `quit via=Esc`，結束碼 1，最後 1 行 `Error: playback stopped: ` 加新訊息 |
| browse 重試 | PASS | `play end ... via=retry license released`，之後 `playing ... attempt=2`。第 25 秒 Esc 回詳細頁，第 28 秒 q，結束碼 0 |

- 這個修正處理了 `docs/qa/G7-RETRY.md` 的觀察（訊息的「等 2 分鐘」和重試按鈕不一致）。

## 原始資料

`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/fe2.log` 與同目錄的 `fe2/`（本機，沒有 commit）。
