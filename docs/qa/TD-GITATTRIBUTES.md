# qa 報告：TD-GITATTRIBUTES

- **Issue：** #480（PR #484）
- **合併 commit：** `304e34b6`（0.11.0）
- **版本：** v0.11.0-rc.1（`cb34ccc1`）
- **日期：** 2026-12-23
- **判定：** PASS（Linux 上能驗證的範圍）

## 方式

- 從主 tree 做暫時的 clone，設 `core.autocrlf=true` 後 checkout。Linux 的 Git 在這個設定下也會把 LF 換成 CRLF，所以可以在 Linux 驗。
- 比對 3 個 commit：rc.1 的 `cb34ccc1`、合併後的 `05545e63`、合併前的 `304e34b6^1`。
- 每份 clone 用完就刪除。

## 結果

| 項目 | `cb34ccc1`（rc.1） | `05545e63` | `304e34b6^1`（合併前） |
|---|---|---|---|
| 追蹤的檔案 | 1146 | 1138 | 1136 |
| `git ls-files --eol` 的 `w/crlf` | 0 | 0 | 1111 |
| `git add --renormalize .` 後改變的檔案 | 0 | 0 | 0 |

- `.gitattributes` 的內容：`* text=auto eol=lf`，`*.png`、`*.jpg`、`*.ump` 是 `binary`。
- rc.1 的工作樹：1121 個 `w/lf`，25 個 `w/-text`（圖片與 `.ump`）。
- 主 tree 的索引沒有 `i/crlf`。
- 需要 CRLF 的檔案：repo 中沒有追蹤 `.bat`、`.cmd`、`.ps1` 檔（`git ls-files` 找到 0 個）。

## 沒有驗證的項目

- 在 Windows 的 clone 上跑 `cargo test`：由 home 確認（issue #480 的 swe 紀錄）。qa 沒有在 Windows 執行。
