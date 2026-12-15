# 測試報告：DEF-DSN-LOGIN

- **Issue／PR：** issue #156，PR #157（head `9f571ff`）
- **Review：** PASS（PR #157 留言）
- **合併 commit：** `ad1fee5`（`tools/issue.py merge 157`）
- **版號線：** v0.4.0
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-15

## 改動檔案（合併 commit 相對 main）

```
 docs/usage.md      |   3 +
 src/disney_auth.rs | 413 +++++++++++++++++++++++++++++++++++++++++++++--------
 2 files changed, 354 insertions(+), 62 deletions(-)
```

Disney+ 登入流程的修正：每個回應換新的 token、`registerDevice` 的 grant 交換、密碼不 `trim`、請求 header、診斷輸出 `OMNIPLAY_DISNEY_DEBUG=1`。

## 檢查程序

1. 合併經 `tools/lowload.sh --max 99` 取得 `nfperf.lock` 後執行，再執行 `tools/issue.py merge 157`。
2. 合併後，把 platform-merge 的 `omniplay`（`1d0ecd0`，程式和 `ad1fee5` 相同）複製出來實測。
3. 經 `tools/lowload.sh --max 4` 執行。用新的暫時 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME`。
4. 沒有執行真實的 `omniplay login disney`，沒有對 Disney+ 送出請求。真實帳號的實測由 lead 安排使用者執行。
5. regress 的 base 是 TD-PSS-VULKAN 合併後（`388bccd`）的結果檔。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 362 passed，2 ignored，0 failed（合併前 357） |
| clippy | `cargo clippy --release --locked --all-targets -- -D warnings`（platform-merge） | exit 0 |
| 合併與 push | `tools/issue.py merge 157` | `MERGED PR #157 (DEF-DSN-LOGIN) as ad1fee5; pushed main` |
| 文件寫法 | `node ~/.claude/skills/sttc/scripts/sttc_lint.mjs docs/usage.md` | `0 finding(s)`（review 非阻擋事項 1） |
| 不存在的服務 | `omniplay login bogus` | exit 2。`unknown service: bogus`，`services: netflix, disney` |
| regress | `tools/regress.sh --base <388bccd 的結果>` | `summary pass=16 diff=0`，exit 0。`lowload=1`，`load_max=3.94` |

- 暫時 `HOME` 內只有 `.config/pulse/cookie`（PulseAudio 自己建立），沒有登入資料檔。
- regress 結果檔的 `commit=unknown`：執行檔是從 platform-merge 複製出來的，regress.sh 讀不到 git 版本。不影響比較。

## 沒有驗證的項目

- review 重點第 2～8 點（token 更新、密碼、header、診斷輸出、機密、身分、請求次數）：以 `cargo test`（362 passed）與 review 為準。
- 真實帳號的登入：lead 安排使用者用 `OMNIPLAY_DISNEY_DEBUG=1 omniplay login disney` 實測（triage 報告第 5 節第 3 項）。

## 交給 qa

- 照 issue #156 的驗收條件。

## 第 2 次修正：PR #165（分支 DEF-DSN-LOGIN2）

- **PR：** PR #165（head `039039c`），review PASS（PR #165 留言）
- **合併 commit：** `1cec9b8`（`tools/issue.py merge 165`）
- **日期：** 2026-12-15

```
 docs/usage.md      |   8 +-
 src/disney_auth.rs | 305 +++++++++++++++++++++++++++++++++++++++++++++++++++--
 2 files changed, 303 insertions(+), 10 deletions(-)
```

密碼改用自己的隱藏輸入函式：只接受可列印的 ASCII，有其他字元時停止登入。密碼提示前提醒關閉輸入法。診斷輸出加 `operations=`。沒有新增相依套件。

### 檢查程序

1. 合併經 `tools/lowload.sh --max 99` 取得 `nfperf.lock` 後執行（等待 183 s），再執行 `tools/issue.py merge 165`。
2. 合併後，把 platform-merge 的 `omniplay`（`e0855e5`，程式和 `1cec9b8` 相同）複製出來實測。
3. 經 `tools/lowload.sh --max 4` 執行（`lowload=1`，`load_max=3.85`）。用新的暫時 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME`。
4. 沒有執行真實的 `omniplay login disney`，沒有對 Disney+ 送出請求。
5. regress 的 base 是 UX-NEXT 合併後（`c029c92`）的結果檔。

### 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 377 passed，2 ignored，0 failed（合併前 374） |
| clippy | `cargo clippy --release --locked --all-targets -- -D warnings`（platform-merge） | exit 0 |
| 合併與 push | `tools/issue.py merge 165` | `MERGED PR #165 (DEF-DSN-LOGIN2) as 1cec9b8; pushed main` |
| 文件寫法 | `node ~/.claude/skills/sttc/scripts/sttc_lint.mjs docs/usage.md` | `0 finding(s)` |
| 不存在的服務 | `omniplay login bogus` | exit 2。`unknown service: bogus`，`services: netflix, disney` |
| regress | `tools/regress.sh --base <c029c92 的結果>` | `summary pass=16 diff=0`，exit 0 |

- 暫時 `HOME` 內只有 `.config/pulse/cookie`，沒有登入資料檔。

### 沒有驗證的項目

- 隱藏輸入（Backspace、Ctrl-U、`ESC`、非 ASCII、Ctrl-C 結束碼 130、終端機設定還原）：要真的終端機。以 `cargo test`（377 passed，用假的輸入來源）與 review 為準。
- 真實帳號的登入：lead 安排使用者實測。
- review 非阻擋事項 1（`tcgetattr` 失敗時回顯沒關）、2（函式庫內 `exit(130)`）：lead 決定併入 D1-LOGIN-BROWSER。
