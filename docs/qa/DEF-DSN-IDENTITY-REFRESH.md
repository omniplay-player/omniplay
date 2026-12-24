# qa 報告：DEF-DSN-IDENTITY-REFRESH

- **Issue：** #569
- **版本：** v0.19.0-rc.3（`f72fd1ef`），`~/.local/bin/omniplay-rc`
- **日期：** 2026-12-24
- **判定：** 試驗，不是正式驗收。第 6 點（舊的登入資料照舊走 BAM）的行為正常。第 1～5、7 點這次沒有可以觀察的事件。

## 方式

- 租約：RC0190-RC3-DSN（Disney+），13:21 歸還。
- 執行 2 次：`play entity-8b489955-…` 1 次（12 秒），`browse` 1 次（不播放，25 秒後按 `q`）。
- 不讀登入資料檔。登入資料是哪 1 種，只從 log 判斷。

## 結果

| 項目 | 結果 |
|---|---|
| 播放 | 取得主播放清單，`license released`，`decode_errors=0` |
| browse | Disney+ 首頁 `page=home ready`，`catalog_cache service=disney page=home wrote titles=241` |
| `[disney] refresh source=identity` | 2 次都沒有 |
| 登入失效、`login expired` | 2 次都沒有 |

- 現在的登入資料在 rc.3 之前寫入，可能沒有來源欄位。它照舊可以用，符合第 6 點。
- 沒有出現 refresh 的 log。可能是登入資料不是 `identity`，或 access token 還沒到換新的時間。

## 最終 rc 要做

- 使用者用 rc 執行 `omniplay login disney --from-browser`，由 lead 開 pane 安排。
- 接著播 1 部片，確認第 3 點：用 `identity` 的 access token 可以播。
- 換新（第 4、7 點）要等 access token 剩 60 秒以內。播放時間超過 token 的效期，才看得到 `refresh source=identity status=<狀態>`。
