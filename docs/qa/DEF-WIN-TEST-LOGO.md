# qa 報告：DEF-WIN-TEST-LOGO

- **Issue：** #462（PR #478）
- **合併 commit：** `ad363f8b`（0.11.0）
- **版本：** v0.11.0-rc.1（`cb34ccc1`）
- **日期：** 2026-12-23
- **判定：** Linux 範圍 PASS。Windows 的項目等 win-lead 在 home 的紀錄。

## Linux 的結果

| 條件 | 步驟 | 結果 |
|---|---|---|
| `hero_logo_box` 通過 | `release/v0.11.0` 的暫時 worktree，`cargo test --lib hero_logo_box`，release 與 debug 各 1 次 | 2 次都是 `1 passed; 0 failed` |
| Linux 的測試數不變 | 改動只有 `src/browse_details.rs` 測試中的 1 個斷言：網址改用 `Path::ends_with` 比對路徑元件，不比對文字。沒有新增或刪除測試。rc.1 整批 1150 passed，0 failed（`docs/releases/v0.11.0-rc.1.md`） | PASS |

## Windows（home）

- home 上 `cargo test --release --locked` 的 `hero_logo_box`：由 win-lead 在 home 用 `cb34ccc1` 確認，結果回來後補在本節。
