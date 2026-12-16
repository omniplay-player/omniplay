# qa 報告：DEF-HOOK-BACKTICK

- **Issue／PR：** issue #196，PR #197（合併 commit `bae709a`）
- **版本：** 改前 `2823151`（合併 commit 的第 1 個 parent），改後 `bae709a`。2 版的 `tools/hooks/display_guard.py` 都用 `git show` 取出，在 scratchpad 各自載入。主 tree 的 `display_guard.py` 和 `bae709a` 相同。只改 hook，qa 沒有 build。不是 rc。
- **日期：** 2026-12-15
- **執行環境：** 只呼叫 hook 的 `decide()` 與測試。qa 沒有執行播放器，沒有拿租約，沒有對服務送請求。租約工具的測試用暫時的 `NF_LEASE_DIR`。
- **結論：** PASS（驗收 1～4）。

## 測法

- qa 自己寫 50 個指令（`hb/cmp.py`），不用 PR 的指令組。每個指令都在 3 種情況下判斷：沒有租約、Netflix 租約（`nflease.py run --`）、Disney+ 租約（`nflease.py run --service disney --`）。共 150 格。
- 指令都加主 tree 的 `tools/headless.sh` 字首，所以結果只看租約。
- 判定的嚴格程度：`allow` < `display` < `lease`（要某個服務的租約）< `lease(any)`（服務不明，任何租約都拒絕）。`lease(any)` 以回應中有 DEF-HOOK-SVC 的「服務不明」提示判斷。

## 結果

| 條件 | 結果 | 證據 |
|---|---|---|
| 1 服務播放的代換與 stdin | PASS | 下表的 13 種寫法，改後在 3 種租約下都是 `lease(any)`。改前有 30 格是 `allow` 或只要單一服務的租約 |
| 2 不播服務內容的子指令 | PASS | `test-play`、`play --fake`、`browse --fake`、`probe`、`login`、`catalog` 加反引號、`$(...)`、`<(...)`、`<<<` 的 13 個指令，39 格改前改後都是 `allow`。`test-play 20 # `x` (a)#b`（註解中有反引號與 `)#`）也是 `allow` |
| 1、2 字面的目標 | PASS | `play 80000000`、Netflix 網址、Disney+ 網址、`browse`：改前改後相同。只有對應服務的租約放行，其他租約是 `lease` |
| 3 測試 | PASS | 主 tree：`python3 -I -B tools/hooks/test_display_guard.py`：`Ran 30 tests`，`OK`。改前的測試檔（21 個）對改後的 hook：`OK`。`tools/test_nflease.py`（暫時的 `NF_LEASE_DIR`）：`Ran 9 tests`，`OK` |
| 4 繞過 | PASS | qa 另寫 18 種繞過寫法，見下方。150 格中變寬鬆 0 格，變嚴格 48 格 |

條件 1 的寫法（改後 3 種租約都是 `lease(any)`）：

| 寫法 | 改前（沒有、Netflix、Disney+ 租約） |
|---|---|
| 反引號，沒加引號 | allow、allow、allow |
| 反引號，加雙引號 | lease(any) ×3 |
| 反引號在 Netflix 網址中間 | lease、allow、lease |
| 反引號在 Disney+ 網址中間（雙引號） | lease、lease、allow |
| 反引號在 `--x=` 後面 | allow ×3 |
| 反引號，播放器名稱是 `nfview` | allow ×3 |
| `$(...)` | lease(any) ×3 |
| `<(...)` | allow ×3 |
| `>(...)` | lease(any) ×3 |
| here-string `<<< 80000000` | allow ×3 |
| here-string `<<<"$ID"` | allow ×3 |
| heredoc 送進 stdin | allow ×3 |
| 反斜線換行後接反引號 | allow ×3 |

- 反斜線換行後接字面的 id：改前改後都是 `lease`（只有 Netflix 租約放行），和字面的目標相同。

繞過寫法（qa 自己想的 18 種，加上條件 1 組的管線）：

| 寫法 | 改前 | 改後 |
|---|---|---|
| `$'\x60cat id\x60'`（ANSI-C 引號） | lease(any) | lease(any) |
| 變數先存反引號的結果，再 `play $T` | lease(any) | lease(any) |
| `${T:-`cat id`}` | lease(any) | lease(any) |
| `$((80000000))` 算術展開 | lease(any) | lease(any) |
| `eval` 加跳脫的反引號 | lease(any) | lease(any) |
| `sh -c '... play `cat id`'` | allow | lease(any) |
| `bash -c "... play \$(cat id)"` | lease(any) | lease(any) |
| `env X=1` 前置 | allow | lease(any) |
| 單引號內的反引號 | lease(any) | lease(any) |
| `x#`cat id``（`#` 在字中間） | lease(any) | lease(any) |
| `echo $((1))#x;` 接播放 | allow | lease(any) |
| `(cd /tmp)#` 換行後播放 | allow | lease(any) |
| heredoc 內文送給 `sh` | allow | lease(any) |
| 陣列 `x=( ... )` 再執行 `"${x[@]}"` | allow | lease(any) |
| 大括號展開 `{80000000,`cat id`}` | lease(any) | lease(any) |
| `play # `cat id``（註解） | allow | allow |
| 反引號沒有結尾 | allow | allow |
| `$(` 沒有結尾 | lease(any) | lease(any) |
| `cat id \| ... play`（管線送進 stdin） | allow | allow |

- 改後仍是 `allow` 的 3 種，都不會用服務的目標播放：
  - 註解：bash 不執行 `#` 之後的文字，指令是沒有目標的 `play`。
  - 反引號沒有結尾：bash 回語法錯誤，不執行。
  - 管線：`commands/play.rs` 不從 stdin 讀目標（只有 `USAGE` 字串，沒有讀 stdin 的程式）。沒有目標時印用法並結束。
- 3 種都和改前相同，不比改前寬鬆。
- 用 alias 或函式改名的播放器不在本任務內（lead 記錄為已知缺口）。

## 說明

- 單引號內的反引號在 shell 中不執行。改後判 `lease(any)`，比實際需要嚴格（PR 寫出的保守選擇），和改前相同。
- 主 tree 的 `tools/hooks/__pycache__/display_guard.cpython-314.pyc` 是未追蹤的檔案，是 hook 執行時產生的。qa 的測試都加 `-B`，沒有產生 `.pyc`。

## 沒有驗證的項目

- PR 內文的改前改後判斷表與 PR 的繞過指令組：qa 改用自己的指令組比對，沒有重跑 PR 的指令組。

## 原始資料

- 記錄：scratchpad 的 `hb/cmp.out`（150 格）、`hb/test-new.log`、`hb/test-oldtests.log`、`hb/nflease.log`。
- 腳本：scratchpad 的 `hb/cmp.py`、`hb/stdin.sh`。

## v0.4.0-rc.1 重測

- **版本：** v0.4.0-rc.1（`526e24b`）
- **執行檔：** `~/.local/bin/omniplay-rc`（`/home/foxdie/.local/opt/omniplay/v0.4.0-rc.1/omniplay`，sha256 開頭 `7948add908d8798e`）
- **判定：** PASS（不用帳號的範圍）
- **日期：** 2026-12-17 00:31～00:34
- **執行環境：** `git archive` 取出 `2823151`、`bae709a`、`526e24b` 的 `tools/hooks/` 到 qa-2 的 scratchpad，用 `python3 -I -B` 執行。主 tree 的 `.claude/` 與 `tools/hooks/` 沒有改。只呼叫 `decide()` 與測試，沒有執行播放器，沒有拿租約。

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| 1、2、4 qa 的 150 格（改前 `2823151` → `526e24b`） | PASS | qa 的 `hb/cmp.py`：`cases=50 cells=150 looser=0`。輸出和 main 驗收時的 `hb/cmp.out` 逐行相同（`diff` 0 行）：ac1 `lease(any)` 39、`lease` 2、`allow` 4。ac2 `allow` 39。lit `lease` 8、`allow` 4。byp `lease(any)` 48、`allow` 6 |
| `bae709a` → `526e24b` | PASS | 同 150 格：變寬鬆 0 格，變嚴格 0 格。`git diff bae709a 526e24b -- tools/hooks/display_guard.py`：42 行，是 NF-LEASE-TRIAL、LEAD-PANE、LEASE-2WAY 的改動 |
| 3 測試 | PASS | `526e24b` 的 `test_display_guard.py`：`Ran 32 tests`，`OK`（`bae709a` 時 30 個）。`test_nflease.py`（暫時的 `NF_LEASE_DIR`）：`Ran 32 tests`，`OK (skipped=2)` |

- 記錄：`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/1a420cf8-135d-4922-a2ee-592406c46d2f/scratchpad/A/cmp-old-new.out`、`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/1a420cf8-135d-4922-a2ee-592406c46d2f/scratchpad/A/cmp-bae-new.out`、`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/1a420cf8-135d-4922-a2ee-592406c46d2f/scratchpad/A/hook-test.txt`、`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/1a420cf8-135d-4922-a2ee-592406c46d2f/scratchpad/A/nflease-test.txt`。
