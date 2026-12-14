# qa 報告：X1-macos-buildprobe

- **Issue／PR：** issue #118，PR #119（合併 commit `633c814`）
- **版本：** main `03051f7`（含 `633c814`）。不屬於任何版本（lead 決定 69 補充 2）。
- **日期：** 2026-12-14
- **方法：** 在主 tree 執行 `tools/macos/build-probe.sh`。只驗證建置腳本。使用者沒有 Mac，`.app` 的啟動測試無限延期。
- **結論：** PASS。結束碼 0。

## 結果

| 項目 | 結果 | 證據 |
|---|---|---|
| 結束碼 | PASS | 0，最後一行 `build-probe: done: .../tools/macos/out/Probe.app` |
| 執行檔格式 | 記錄 | `Mach-O 64-bit arm64 executable` |
| 連結的程式庫 | 記錄 | AVFoundation、Foundation、libobjc、libSystem |
| AVPlayer 類別 | 記錄 | `_OBJC_CLASS_$_AVPlayer` 綁定到 AVFoundation |
| 簽章 | 記錄 | `rcodesign verify` 只有腳本允許的 3 行訊息。Info.plist 與 CodeResources 的 digest 都在 code directory 內（`ok`） |

- 執行時間 0 秒。`tools/macos/probe/target/` 已有 platform 建置的快取，cargo 沒有重新編譯。
- 輸出在 `tools/macos/out/`，已列在 `tools/macos/.gitignore`。`git status` 沒有新檔案。
- lead 決定 65 補充 2：結束碼 0 就是通過，不用 `rcodesign verify` 判定。
