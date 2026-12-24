# qa 報告：DEF-PLAY-ERRMSG-CAUSE

- **Issue：** #592（PR #604）
- **合併 commit：** `b3e1f54f`（0.20.0）。測試報告 `docs/test-reports/DEF-PLAY-ERRMSG-CAUSE.md`。
- **執行檔：** main `1d9694bb`，用 `git archive` 取出後 build。
- **日期：** 2026-12-24
- **判定：** PASS。不支援的原因會顯示在畫面，不再寫「請檢查網路」。只用單元測試與程式碼檢查，沒有用服務帳號。

## 結果

| 驗收 | 方式 | 結果 |
|---|---|---|
| 1 單元測試 | `cargo test --release --locked --lib -- start_error_text_picks_unsupported` | `1 passed; 0 failed` |
| 2 假資料或測試輔助 | 同上。測試用本機 HTTP 送沒有 `EXT-X-MAP` 的播放清單 | 文字開頭是「這部片的分段格式不支援」，沒有「網路」。包 2 層 `context` 後結果相同。`HTTP 503` 等一般錯誤回網路的文字 |
| 3 build、test、clippy、regress | platform 的測試報告 | 都通過，`summary pass=16 diff=0` |

## 程式碼檢查

- 4 種不支援的錯誤改成 `Unsupported`：
  - 加密方式（media playlist 與 master playlist 各 1 處）。
  - 沒有 `EXT-X-MAP`。
  - 分段沒有 `EXT-X-MAP`（TS 分段）。
  - `EXT-X-MAP` 超過上限。
- 畫面文字由 `start_error_text` 決定。命令列播放與 `browse` 播放 2 條路徑都改用它。
- browse 的 log 行 `play engine start failed` 照舊，網址的參數已遮蔽。

## 沒有做的項目

- 沒有開視窗重現。目前沒有可以讓 engine 讀本機播放清單的指令。
- 實際帳號：rc.2 試驗時，Disney+ 的 1 部片因為 19 個 `EXT-X-MAP`（上限 16）停止。當時畫面寫「請檢查網路」（`docs/qa/DEF-DSN-NOPLAYBACK.md`）。這個情況已改成 `Unsupported`。DEF-DSN-EXTXMAP-LIMIT 會改上限，所以沒有另外用帳號重播。
