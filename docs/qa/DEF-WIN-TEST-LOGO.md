# qa 報告：DEF-WIN-TEST-LOGO

- **Issue：** #462（PR #478）
- **合併 commit：** `ad363f8b`（0.11.0）
- **版本：** v0.11.0-rc.1（`cb34ccc1`）
- **日期：** 2026-12-23
- **判定：** PASS（Linux 範圍與 home）

## Linux 的結果

| 條件 | 步驟 | 結果 |
|---|---|---|
| `hero_logo_box` 通過 | `release/v0.11.0` 的暫時 worktree，`cargo test --lib hero_logo_box`，release 與 debug 各 1 次 | 2 次都是 `1 passed; 0 failed` |
| Linux 的測試數不變 | 改動只有 `src/browse_details.rs` 測試中的 1 個斷言：網址改用 `Path::ends_with` 比對路徑元件，不比對文字。沒有新增或刪除測試。rc.1 整批 1150 passed，0 failed（`docs/releases/v0.11.0-rc.1.md`） | PASS |

## Windows（home）

- 引用 issue #462 的 win-lead 留言。**電腦：** home（Windows 11，組建 22621），commit `cb34ccc1`，由 win-lead 在 2026-12-23 執行。qa 沒有在 Windows 執行。
- `cargo test --release --locked --no-fail-fast`：`hero_logo_box` ok。整套 lib 1036 passed、0 failed、3 ignored，`omniplay` 30 passed、0 failed。
- **判定：** PASS（Linux 與 home）。
