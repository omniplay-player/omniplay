# 測試報告：TD-ONEBIN-TOOLS

- **Issue／PR：** issue #134，PR #135（head `d54a3cf`）
- **Review：** 第 4 次 PASS（PR #135 留言）
- **合併 commit：** `1b2998c`（`tools/issue.py merge 135`，父 commit `e4d4740`）
- **版號線：** v0.4.0
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-15

## 改動檔案（合併 commit 相對 main）

28 個檔，912 行新增，248 行刪除。主要是：

- `Cargo.toml`、`src/bin/omniplay/`：執行檔名稱改成 `omniplay`。
- `tools/release.py`、`tools/test_release.py`：0.4.0 起安裝 `omniplay` 與 `nfview`、`nfplay` 相容外殼。v0.3.x hotfix 線照舊方式安裝。
- `tools/headless.sh`、`tools/regress.sh`、`tools/nflease.py`、`tools/play.sh`、`tools/sigrepro.py`、`tools/perf/*`：改用 `omniplay`。
- `tools/hooks/display_guard.py`、`tools/hooks/test_display_guard.py`：hook 規則。

## 檢查程序

1. 確認主 tree 暫存區是空的，而且沒有進行中的合併。
2. 記錄真的目錄與安裝目錄（`stat -c '%n %F %Y'`、`ls -l ~/.local/opt/nfplay/ ~/.local/bin/`，不讀內容）。
3. 執行 `tools/issue.py merge 135`。
4. `nfperf.lock` 當時有量測在用，所以沒有重新 build 主 tree。執行檔用 `../wt/platform-merge` 的 `omniplay`。它和 `1b2998c` 的差異只有文件（`docs/qa/` 2 份、`docs/releases/next.md`、`tasks/backlog.md`）。
5. 實測一律用暫時的 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME`。暫時 HOME 放假的 `nfplay` 舊目錄與 1 個標記檔。
6. 結束後再記錄 1 次真的目錄與安裝目錄。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0。`target/release/omniplay` 產生 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 283 passed，1 ignored，0 failed |
| clippy | `cargo clippy --release --locked --all-targets -- -D warnings`（platform-merge） | exit 0 |
| 合併與 push | `tools/issue.py merge 135` | `MERGED PR #135 (TD-ONEBIN-TOOLS) as 1b2998c; pushed main` |
| 驗收條件 4 | `python3 -I tools/hooks/test_display_guard.py` | `Ran 15 tests`，`OK` |
| 驗收條件 2（安裝邏輯） | `python3 -I tools/test_release.py` | `Ran 10 tests`，`OK` |
| 驗收條件 3 | `omniplay play https://example.com/x` | exit 2，stderr 1 行 `無法播放：不認得的網址或 id：…` |
| 驗收條件 3 | `NFVIEW_UI_SCRIPT="2:key=q" tools/headless.sh omniplay browse --fake tests/fixtures/browse` | exit 0，`page=home ready ms=507` |
| 驗收條件 3 | `omniplay login netflix`（pty，不輸入任何值，5 秒後結束） | 出現登入提示 `Paste cookie values from Chrome …` |
| 驗收條件 6 | 同上 3 個指令之後，看暫時 HOME | `login` 觸發搬移，印 `migrate config ok`、`migrate netflix ok`。`.config/nfplay` → `.config/omniplay/netflix`、`.config/nfview` → `.config/omniplay`、`.local/share/nfplay` → `.local/share/omniplay` 都是符號連結。舊路徑讀得到標記檔 |
| 真的目錄 | 前後 `stat -c '%n %F %Y'` | 相同。`~/.config/nfplay`、`~/.local/share/nfplay` 是 directory，`omniplay` 不存在 |
| 真的安裝目錄 | 前後 `ls -l ~/.local/opt/nfplay/ ~/.local/bin/` | 相同 |

- `play https://example.com/x` 與 `browse --fake` 沒有用到設定路徑，所以沒有搬移。第 1 個用到路徑的是 `login`。

## 沒有驗證的項目

- 驗收條件 1 的 regress 與「沒有 `target/release/nfview`」：主 tree 沒有重新 build。改名後的 `regress.sh` 用真的 `HOME` 會觸發搬移（見下方）。以 PR #135 內文為準。
- 驗收條件 2、3 的外殼（`file` 輸出、經外殼執行）：沒有在暫時目錄跑 `release.py` 安裝。安裝邏輯以 `test_release.py` 與 PR 內文為準。
- 驗收條件 5 的 `rg` 例外清單：以 PR 內文為準。

## 注意

- `cargo build` 不會刪除舊的 `target/release/nfview` 與 `nfplay`。主 tree 與各 worktree 的 `target/release/` 會留下舊檔。
- lead 決定 58：真的目錄在 qa 第 1 次用 0.4.0 的 rc 時搬移。`1b2998c` 之後，`tools/headless.sh`、`tools/regress.sh` 用 `omniplay`。用真的 `HOME` 跑會用到路徑的指令（例如 `test-play`、`login`、regress），就會搬移。在那之前，各角色的測試要用暫時的 `HOME` 與 `XDG_*`。

## 交給 qa

- 照 REQ-CLI-062、056、013、040、030、053、057、042、058、055 (5) 驗收。
- 真的目錄的第 1 次搬移照 lead 決定 58，在 0.4.0 rc 時做。
