# qa 報告：TD-ONEBIN-TOOLS

- **Issue／PR：** issue #134（合併 commit `1b2998c`）
- **版本：** main `af4065b`（含 `1b2998c`）。build 到 scratchpad 的另一個 target 目錄（02:44:45）。主 tree 的執行檔不變。不是 rc（v0.4.0）。
- **日期：** 2026-12-15 02:31～05:20
- **執行環境：** 每次執行播放器都用暫時的 `HOME`。安裝用 `OMNIPLAY_RELEASE_ROOT=<暫時目錄>`，呼叫 `tools/release.py` 的 `install()` 與 `link()`，和 rc 的步驟相同。regress 另設暫時的 `XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME`，經 `tools/lowload.sh --max 4`。沒有用 Netflix，沒有登入。
- **結論：** PASS（驗收條件 1～7）。另有 1 項不屬於本任務的發現：真的目錄在 02:35:45 已經搬移，見「發現」。

## 結果

| 條件 | 結果 | 證據 |
|---|---|---|
| 1 執行檔名稱 | PASS | `cargo build --release --locked --bins` 結束碼 0（1m 59s）。release 目錄的執行檔：`nfpoc`、`omniplay`。沒有 `nfview`、`nfplay` |
| 1 regress | PASS | `--base` 是 main 的 `nfview` 結果（TD-RENAME-DIRS 的 regress）：`summary pass=16 diff=0`，`load_max=2.69 lowload=1` |
| 2 新方式安裝 | PASS | `installed v0.4.0-rc.1 links ['omniplay-rc', 'nfview-rc', 'nfplay-rc']`。`bin/omniplay-rc` 連到 `v0.4.0-rc.1/omniplay`。`nfview-rc`、`nfplay-rc` 的 `file` 輸出是 `POSIX shell script`。`omniplay-rc` 是 `ELF 64-bit LSB pie executable`。安裝目錄的 `nfpoc` 0 個 |
| 2 舊方式安裝 | PASS | 用 v0.3.0-rc.1 的 `nfview`、`nfplay`：`installed v0.3.1-rc.1 links ['nfview-rc', 'nfplay-rc']`。`bin/nfview-rc`、`bin/nfplay-rc` 連到 `v0.3.1-rc.1/` 的執行檔。沒有 `omniplay-rc` |
| 2 真的安裝目錄不變 | PASS | 開始前與結束後 `ls -l ~/.local/opt/nfplay/ ~/.local/bin/` 相同。`~/.local/opt/omniplay` 不存在 |
| 3 `nfview-rc play https://example.com/x` | PASS | 第 1 行 `nfview-rc 已改名，改用 omniplay-rc（相容外殼，0.5.0 移除）`。第 2 行起和 `omniplay-rc` 相同。2 個結束碼都是 2 |
| 3 `nfplay-rc play 123`、`test-play` | PASS | 各印 1 行，例如 `nfplay-rc 已停用，改用 omniplay-rc play 123`。結束碼 2。沒有開視窗 |
| 3 `nfview-rc browse --fake` | PASS | 經 `tools/headless.sh`，結束碼 0。第 1 行是改名提示，`page=home ready ms=507` |
| 3 `login` | PASS | `nfview-rc login netflix`、`omniplay-rc login netflix`、`nfplay-rc login`：都出現登入提示與 `NetflixId:` 輸入行。沒有輸入任何值，6 秒後送 INT 結束（結束碼 124）。`nfplay-rc login` 先印 `nfplay-rc 已停用，改用 omniplay-rc login netflix`。nfview 與 omniplay 的輸出從第 2 行起相同（不算 `migrate` 行） |
| 4 hook 規則 | PASS | `tools/hooks/test_display_guard.py`：`Ran 15 tests`，`OK`。`tools/test_release.py`：`Ran 10 tests`，`OK` |
| 5 名稱檢查 | PASS | 12 筆，全部在 `docs/usage.md`，都是例外。逐筆見下表 |
| 6 經外殼搬移 | PASS | 暫時 `HOME` 放舊的 `.config/nfplay`（含假檔案 `marker`）、`.config/nfview`、`.local/share/nfplay`。`nfview-rc login netflix` 印 `migrate config ok`、`migrate netflix ok`、`migrate data ok`。3 個舊路徑變成連結，指向 `omniplay` 的新目錄。經舊路徑讀 `marker` 得到 `m` |
| 7 `cargo test`、clippy | PASS | 依 platform 的結果（`docs/test-reports/TD-ONEBIN-TOOLS.md`）：lib 283 passed，1 ignored，0 failed。clippy exit 0 |

### 條件 5 的 12 筆

| 行 | 內容 | 例外的種類 |
|---|---|---|
| 36、37 | 0.3.x 的安裝位置 `~/.local/opt/nfplay/` 與 hotfix 的安裝方式 | 舊路徑 |
| 41、45、46、47 | `nfview`、`nfview-rc`、`nfplay`、`nfplay-rc` 外殼的說明 | 相容外殼 |
| 57 | 海報快取 `~/.cache/nfview/posters/` | 快取目錄不搬（第 81 行），路徑仍是這個名稱 |
| 63、67、68、69 | 搬移前的舊目錄名稱與對照表 | 舊路徑 |
| 81 | `~/.cache/nfview/` 不搬 | 舊路徑 |

`tools/headless.sh`、`tools/regress.sh`、`tools/measure.sh` 沒有命中。

## 發現：真的目錄已經搬移

- 開始時（02:31:40）`~/.config/nfplay`、`~/.local/share/nfplay` 是目錄，`omniplay` 的 2 個目錄不存在。
- 結束時（05:20:33）2 個舊路徑都是連結，`~/.config/omniplay`、`~/.local/share/omniplay` 是目錄。連結的時間是 02:35:45。
- `~/.local/opt/nfplay/` 與 `~/.local/bin/` 沒有改變。
- 原因不是本次測試：
  - 本次執行播放器的每個指令都設了暫時的 `HOME`。
  - 02:35:45 時，本腳本還在等 build 鎖或在 build。
  - 同一時段，qa 另一個工作（G6-SEEK-FIX2）的執行檔是 `61529cb` 的 build，不含 `ac541f1`，沒有搬移的程式。
- 02:35:45 是哪個角色的哪個指令，qa 查不到。請 lead 確認這次搬移是否預期。搬移的結果正確：舊路徑連到新目錄。qa 沒有讀目錄的內容。

## 原始資料

- 記錄：scratchpad 的 `onetools.log`、`onetools/real-before.txt`、`onetools/real-after.txt`、`onetools/names.txt`、`onetools/regress.txt`。
- 腳本：scratchpad 的 `onetools.sh`。

## v0.4.0-rc.1 重測

- **版本：** v0.4.0-rc.1（`526e24b`）
- **執行檔：** `~/.local/bin/omniplay-rc`（`/home/foxdie/.local/opt/omniplay/v0.4.0-rc.1/omniplay`，sha256 開頭 `7948add908d8798e`）
- **判定：** PASS（不用帳號的範圍）
- **日期：** 2026-12-17 00:31～00:36
- **執行環境：** 每次執行播放器都用新的暫時 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME`，設 `OMNIPLAY_NO_AUDIO=1`。外殼用 rc 安裝的 `~/.local/bin/nfview-rc`、`nfplay-rc`、`omniplay-rc`。安裝檢查用 `526e24b` 的 `tools/release.py` 的 `install()` 與 `link()`，`OMNIPLAY_RELEASE_ROOT=<暫時目錄>`，來源是 rc 的安裝目錄。真的 `~/.local` 沒有重新安裝。沒有用 Netflix，沒有登入。load 30.86～32.56。

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| 1 執行檔名稱 | PASS | rc 的安裝目錄 `~/.local/opt/omniplay/v0.4.0-rc.1/` 只有 `omniplay`。沒有 `nfview`、`nfplay`、`nfpoc` |
| 1 regress | PASS | qa-2 的 rc regress：`summary pass=16 diff=0`，`load_max=35.45 lowload=1`（`--max 99 --hold 1`，`--base` 是 platform 的 m187 結果） |
| 2 rc 的安裝（唯讀檢查） | PASS | `~/.local/bin/omniplay-rc` 連到 `/home/foxdie/.local/opt/omniplay/v0.4.0-rc.1/omniplay`。`nfview-rc`、`nfplay-rc` 的 `file` 輸出是 `POSIX shell script`。`omniplay-rc` 是 `ELF 64-bit LSB pie executable`。`~/.local/opt/omniplay` 與 `~/.local/bin` 的 `nfpoc` 0 個 |
| 2 新方式安裝（暫時目錄） | PASS | rc：`installed v0.4.0-rc.1 links ['omniplay-rc', 'nfview-rc', 'nfplay-rc']`，`bin/omniplay-rc` 連到 `v0.4.0-rc.1/omniplay`。正式版（suffix 空字串）：`installed v0.4.0 links ['omniplay', 'nfview', 'nfplay']`，`bin/omniplay` 連到 `v0.4.0/omniplay`。4 個外殼都是 `POSIX shell script`。`nfpoc` 0 個 |
| 2 舊方式安裝（暫時目錄） | PASS | 用 v0.3.0-rc.1 的 `nfview`、`nfplay`：`installed v0.3.1-rc.1 links ['nfview-rc', 'nfplay-rc']`。`bin/nfview-rc`、`bin/nfplay-rc` 連到 `v0.3.1-rc.1/` 的執行檔。沒有 `omniplay-rc` |
| 2 舊的安裝目錄不變 | PASS | 開始前與結束後 `ls -lR ~/.local/opt/nfplay/` 相同 |
| 3 `nfview-rc play https://example.com/x` | PASS | 第 1 行 `nfview-rc 已改名，改用 omniplay-rc（相容外殼，0.5.0 移除）`。第 2 行起和 `omniplay-rc` 相同。2 個結束碼都是 2 |
| 3 `nfplay-rc play 123`、`test-play` | PASS | 各印 1 行，例如 `nfplay-rc 已停用，改用 omniplay-rc play 123`。結束碼 2。沒有開視窗 |
| 3 `nfview-rc browse --fake` | PASS | 經 `tools/headless.sh`，結束碼 0。第 1 行是改名提示，`page=home ready ms=59` |
| 3 `login` | PASS | 見下面 REQ-CLI-030、053 的 2 列 |
| 4 hook 規則 | PASS | `526e24b` 的 `tools/hooks/test_display_guard.py`：`Ran 32 tests`，`OK`。`tools/test_release.py`：`Ran 10 tests`，`OK`。都用 `python3 -I -B` 在 qa-2 的 scratchpad 執行 |
| 5 名稱檢查 | PASS | `git grep -n -E 'nfview\b\|nfplay\b' 526e24b -- docs/usage.md tools/headless.sh tools/regress.sh tools/measure.sh`：11 筆，全部在 `docs/usage.md`，都是例外。第 36、37 行是舊的安裝位置。第 41、45、46、47 行是相容外殼。第 64、68、69、70 行是搬移的對照。第 82 行是不搬的快取目錄。main 驗收時 12 筆，第 57 行的海報快取路徑已經不在 |
| 6 經外殼搬移 | PASS | 暫時 `HOME` 放舊的 `.config/nfplay`（含假檔案 `marker`）、`.config/nfview`、`.local/share/nfplay`。`nfview-rc login netflix` 印 `migrate config ok`、`migrate netflix ok`、`migrate data ok`。3 個舊路徑變成連結，指向 `omniplay` 的新目錄。經舊路徑讀 `marker` 得到 `m` |
| 7 `cargo test`、clippy | PASS | rc 的 `cargo test --release --locked`（platform，`docs/releases/v0.4.0-rc.1.log`，`526e24b`）：lib 587 passed，0 failed，4 ignored。omniplay bin 19 passed。rc 沒有跑 clippy，clippy 以合併時 platform 的結果為準 |
| REQ-CLI-030（rc 套件） | PASS | 空的暫時 `HOME` 與 `XDG_CONFIG_HOME`，不輸入任何資料，stdin 是 `/dev/null`（EOF）。`nfplay-rc login`：stderr 第 1 行 `nfplay-rc 已停用，改用 omniplay-rc login netflix`，接著是 Netflix 的登入提示（`Paste cookie values from Chrome ...`）。沒有終端機可以讀隱藏的輸入，結束碼 1：`Error: No such device or address (os error 6)`。暫時目錄沒有登入資料，只有 4 個 mesa 的快取檔。`nfplay-rc play 123`、`nfplay-rc test-play`：各 1 行提示，結束碼 2，沒有開視窗。`file` 顯示 `nfplay-rc` 是 shell 腳本 |
| REQ-CLI-053（rc 套件） | PASS | 同樣用 EOF。`nfview-rc login netflix` 與 `omniplay-rc login netflix`：stdout 相同，stderr 除了第 1 行提示，其餘相同（暫時目錄的路徑換成同一個字串後比較），2 個結束碼都是 1。`nfplay-rc login` 的 stderr 從第 2 行起也和 `omniplay-rc login netflix` 相同。`nfview-rc browse --fake`、`nfview-rc play https://example.com/x` 見上面條件 3 |
| REQ-CLI-056（rc 套件） | PASS | 見上面條件 2 的 4 列：暫時目錄的 `omniplay-rc` 指向新版。4 個外殼（`nfview`、`nfview-rc`、`nfplay`、`nfplay-rc`）都是 shell 腳本，不是 ELF。安裝目錄沒有 `nfpoc`。`~/.local/opt/nfplay/` 不變 |

- 記錄：`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/1a420cf8-135d-4922-a2ee-592406c46d2f/scratchpad/A/tools.log`、同目錄的 `tools/`、`hooks.log`。
