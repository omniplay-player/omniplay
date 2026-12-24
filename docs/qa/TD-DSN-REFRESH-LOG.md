# qa 報告：TD-DSN-REFRESH-LOG

- **Issue：** #568
- **版本：** v0.19.0-rc.4
- **執行檔：** `omniplay-rc`，`omniplay 0.1.0 (043bc511)`。內含 TD-DSN-REFRESH-LOG（pick `a4c51ba6`）。
- **日期：** 2026-12-24
- **判定：** PASS。實際使用中沒有發生換新失敗，第 1 點的 log 格式依單元測試。

## 方式

- 單元測試與 CI：照決定 191 不在本機重跑。依據是 platform 的 rc 報告 `docs/releases/v0.19.0-rc.4.md`（build／test PASS）。
- 實際使用：RC0190-RC4-DSN（Disney+）租約下的 4 次 `browse`，加上 rc.2、rc.3 的試驗（`docs/qa/DEF-DSN-NOPLAYBACK.md`、`docs/qa/DSN-AUDIO-PREF.md`）。

## 結果

| 驗收條件 | 結果 | 判定 |
|---|---|---|
| 1. 換新失敗時印 1 行 | 實際使用中沒有換新失敗。格式由單元測試涵蓋 | PASS |
| 2. 換新成功時不多印 | rc.4 的 4 次 browse 都沒有 `refresh` 的行，也沒有多餘的行 | PASS |
| 3. 單元測試 | rc 報告 build／test PASS | PASS |
| 4. 其他行為不變 | 4 次都正常列設定檔、讀首頁。第 3 次從首頁播放成功，`license released` | PASS |
| 5. Windows 與 Linux 的 `cargo test`、CI | review 與 platform 的項目 | 不適用 |

- 這段時間沒有換新，所以沒有看到成功或失敗的實際 log 行。
