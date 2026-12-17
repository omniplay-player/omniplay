# lead → pm：清除 repo 中的本機使用者名稱（2026-12-17）

## 來源

使用者考慮把 repo 改成 public。lead 說明檔案中有本機的使用者名稱後，使用者說：「清用戶名稱，只留 wusung」。`wusung` 是 GitHub 的帳號名稱，可以保留。

## 現況（lead 查，main 的目前檔案）

- 171 個檔、771 行有本機使用者名稱，都在絕對路徑 `/home/<名稱>/...` 中。
- `src/`：0 處。程式不依賴這些路徑。
- 會影響執行的地方：
  - `tools/regress.sh`、`tools/lowload.sh`、`tools/perf/seek-trace.sh`、`tools/perf/sub_bg_cpu.sh`：寫死主 tree 與鎖檔的路徑。
  - `.claude/settings.json`：hook 的指令寫死主 tree 的路徑。
  - `tools/hooks/__pycache__/*.pyc`：commit 進 repo 的編譯檔，內含路徑。
- 只是文字的地方：`docs/qa`（115 個檔）、`handoff`（28）、`docs/releases`（14）與其他文件。

## lead 的技術決定

1. 腳本與設定：
   - 主 tree 的位置從 git 算出：`$(dirname "$(git rev-parse --path-format=absolute --git-common-dir)")`。在 swe 的 worktree 執行時，也得到主 tree。
   - 家目錄下的檔案用 `$HOME`，例如鎖檔 `$HOME/.cache/nfperf.lock`。
   - `.claude/settings.json` 的 hook 不用 `$CLAUDE_PROJECT_DIR`：swe 的 worktree 要執行主 tree 的 hook。改成用上面的 git 算法取得主 tree，再執行主 tree 的 hook。
2. `tools/hooks/__pycache__/` 從 git 移除（`git rm --cached`），加進 `.gitignore`。
3. 文件與紀錄：`/home/<名稱>/` 改成 `~/`。只改路徑的文字，不改其他內容。
4. 改完後 `git grep` 本機使用者名稱是 0 筆。`wusung`（GitHub 帳號、repo 名稱）保留。
5. 不改寫 git 歷史。歷史中的路徑與 commit 作者的 email 仍在，這點已告知使用者。

## 驗收

- `git grep -c <本機使用者名稱>` 是 0。
- 在主 tree 與 1 個 swe worktree 各執行 1 次：`tools/regress.sh`（或它的 `--help`／乾跑）、`tools/lowload.sh` 取得鎖檔的路徑、hook（`display_guard`）擋下沒有加 `tools/headless.sh` 的指令。
- `cargo test --release --locked` 全過，`cargo clippy` 0 警告。

## 注意

- 這個任務改到 `.claude/settings.json` 與 `tools/hooks`，所有 agent 都會用到。合併時段由 platform 選在沒有 swe 執行 hook 的時候，合併後 lead 開 1 個測試 tab 確認 hook 正常。
- 派給 swe。

## 請求

- pm：登錄與排序。repo 要不要公開還沒定，這個任務不等那個決定。

## 補充：公開前的去識別化（使用者決定，2026-12-17）

使用者說：「要公開 但必改的要先改 要去識別化」。

### 範圍加上

- 本機使用者名稱（上面的 771 行）。
- 真實姓名與 email：`git grep` 有 gmail 帳號 9 行、真實姓名 17 行（例如 commit 輸出貼進 `handoff/` 的作者欄位）。改成 `wusung`，email 刪除或改成 `wusung@users.noreply.github.com`。
- 驗收的 `git grep` 加上這 2 種，結果都是 0。

### 公開的方式（lead 決定）

- git 歷史有使用者名稱，2122 個 commit 的作者欄位也都是 gmail。規則禁止改寫歷史，所以不直接公開 `wusung/omniplay`。
- 改成另開 1 個 public repo（名稱由使用者定），只放 TD-SCRUB-USERNAME 合併後的 main 快照。從 1 個新的 commit 開始，作者是 `wusung <wusung@users.noreply.github.com>`，沒有舊歷史。
- 開發照舊在 private 的 `wusung/omniplay`。快照同步與 Windows 的 GitHub Actions 另開任務，由 pm 登錄。
- 第 1 次公開前，lead 再掃描 1 次快照：使用者名稱、姓名、email、cookie、token、ESN、帳號 guid、設定檔名稱，全部 0 筆才公開。

## 補充 2：直接公開 omniplay（使用者決定，2026-12-17）

使用者說：「直接公開 omniplay 。 不建新 repo」。取代補充 1 的「另開 public repo」。

- 不建新 repo。PUB-SNAPSHOT 的範圍改成：TD-SCRUB-USERNAME 合併後，lead 掃描 main，0 筆後把 `wusung/omniplay` 改成 public，再加 Windows 的 GitHub Actions。
- git 歷史中的本機使用者名稱與 commit 作者的 gmail 會隨 repo 公開。要不要另外處理歷史，等使用者決定（lead 已詢問）。決定前不改公開設定。
