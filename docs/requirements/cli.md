# 執行檔合併需求（nfplay 併入 nfview）

本文件寫出 nfplay 與 nfview 合併成一個執行檔的需求，每條都可驗收。來源是 coordinator 轉達的使用者決定（2026-12-14）。任務是 `tasks/backlog.md` 的 TD-ONEBIN，版本是 0.4.0。lead 決定 57 把它拆成 TD-ONEBIN-LOGIN、TD-ONEBIN-SPLIT、TD-ONEBIN-TOOLS 3 個任務，依序做。用詞與條目格式和 `docs/requirements/player.md` 相同。

## 前提

- 合併後，使用者只需要 `nfview`。
- nfplay 的 mpv 播放指令（`play`、`test-play`）移除，連帶移除 libmpv 的程式。POC 測試指令（`test-license`、`test-decrypt`、`probe`、`bench`）移到開發用執行檔 `nfpoc`。
- 設定與資料目錄沿用，0.4.0 不搬（lead 決定 57）。
- 驗收不讀、不印真實的 cookie 與 MSL 金鑰。

## 用詞

| 詞 | 意思 |
|---|---|
| 登入資料目錄 | `~/.config/nfplay/`（cookie、MSL 金鑰）與 `$XDG_DATA_HOME/nfplay/cdm/`（CDM 裝置憑證）。路徑不變 |
| 相容外殼 | 0.4.0 保留的 `nfplay` 指令，是 `tools/release.py` 產生的 shell 腳本 |
| 使用者指令 | `login`、`browse`、`play`、`catalog` |
| 開發用指令 | nfview 的 `test-*` 指令 |

## 1. 登入

| REQ-ID | 敘述 | 驗收條件 | 里程碑 |
|---|---|---|---|
| REQ-CLI-001 | `nfview login` 取代 `nfplay login`，行為相同：提示要貼的 cookie 名稱，輸入不顯示，寫進登入資料檔（權限 600），再向網站驗證。 | `nfview` 的說明列出 `login`。執行 `nfview login`，兩個必填欄位都直接按 `Enter`，程序印出必填的錯誤，結束碼不是 0，登入資料檔沒有改變（用 `stat -c '%Y %s'` 比對）。review 檢查程式碼：輸入用不顯示的提示讀取，只寫進登入資料檔，不寫 log。選做：使用者用 `nfview-rc login` 登入 1 次，結果是 `OK`。 | TD-ONEBIN-LOGIN |
| REQ-CLI-002 | 登入失效的重新登入畫面（REQ-MSV-041）顯示的 Netflix 登入指令是 `nfview login`。 | 照 REQ-MSV-041 的方法開啟 Netflix 的重新登入畫面。畫面上的指令是 `nfview login`。 | M5 |

## 2. 指令整理

| REQ-ID | 敘述 | 驗收條件 | 里程碑 |
|---|---|---|---|
| REQ-CLI-010 | `nfview` 的說明分 2 段。第 1 段只列使用者指令。第 2 段標「開發用」，列開發用指令。 | 執行 `nfview` 不帶參數與 `nfview --help`。第 1 段只有 `login`、`browse`、`play`、`catalog`。第 2 段的標題有「開發用」，列出所有 `test-*` 指令。 | TD-ONEBIN-SPLIT |
| REQ-CLI-011 | nfplay 的每個指令都有去處：`login` 到 `nfview login`；`play`、`test-play` 移除；`test-license`、`test-decrypt`、`probe`、`bench` 到 `nfpoc`。 | `src/bin/nfplay.rs` 不存在。`nfpoc` 不帶參數執行，說明列出 4 個 POC 指令，沒有 `login`、`play`、`test-play`。 | TD-ONEBIN-SPLIT |
| REQ-CLI-012 | 移除 mpv 播放的同時，移除 libmpv 的程式。nfview 的行為不變。 | `rg -n 'link\(name = "mpv"\)' src` 沒有結果。`ldd target/release/nfview` 與 `ldd target/release/nfpoc` 的輸出沒有 `mpv`。`tools/regress.sh` 全部 PASS。`cargo test` 只少掉已刪功能的測試，PR 列出清單。 | TD-ONEBIN-SPLIT |
| REQ-CLI-013 | release 不安裝 `nfpoc`。 | 照 REQ-CLI-040 的方法安裝到暫時目錄。安裝目錄與 `bin` 目錄沒有 `nfpoc`。 | TD-ONEBIN-TOOLS |

## 3. 設定與資料目錄

REQ-CLI-021、022（目錄搬移）已刪除，編號不重用。lead 決定 57 定了 0.4.0 沿用目錄。之後要搬時另開任務，sa 再寫需求。

| REQ-ID | 敘述 | 驗收條件 | 里程碑 |
|---|---|---|---|
| REQ-CLI-020 | 登入資料目錄的路徑不變。升級後，使用者不用重新登入，CDM 不用重新佈建。 | qa 在已登入的機器上，安裝新版後第一次執行 `nfview play <id>`。10 秒內開始播放，沒有登入提示。log 沒有 CDM 佈建的紀錄。 | TD-ONEBIN-TOOLS |

## 4. 相容外殼

| REQ-ID | 敘述 | 驗收條件 | 里程碑 |
|---|---|---|---|
| REQ-CLI-030 | 0.4.0 保留 `nfplay` 相容外殼，release 安裝成 `~/.local/bin/nfplay`。`nfplay login` 印 1 行「改用 nfview login」的提示，再執行 `nfview login`。其他子指令印 1 行提示，寫出改用的 nfview 指令，結束碼 2。移除外殼的版本由 pm 決定。 | 執行 `nfplay login`，stderr 第一行是改用 `nfview login` 的提示，接著出現登入提示。執行 `nfplay play 123` 與 `nfplay test-play`，stderr 各有 1 行提示，結束碼都是 2，沒有開啟視窗。`file ~/.local/bin/nfplay` 顯示是 shell 腳本。 | TD-ONEBIN-TOOLS |

## 5. 工具與文件

| REQ-ID | 敘述 | 驗收條件 | 里程碑 |
|---|---|---|---|
| REQ-CLI-040 | `tools/release.py` 只安裝 `nfview` 執行檔，`-rc` 連結只有 `nfview-rc`。`nfplay` 與 `nfplay-rc` 是相容外殼。 | 設 `NFPLAY_RELEASE_ROOT`（或 lead 改的名稱）到暫時目錄，執行 `release.py` 的安裝步驟。`nfview-rc` 指向新版。`nfplay` 與 `nfplay-rc` 是 shell 腳本，不是 ELF 執行檔。 | TD-ONEBIN-TOOLS |
| REQ-CLI-041 | `tools/hooks/display_guard.py` 的 Netflix 規則比對 `nfview play <Netflix id>` 與 `nfview-rc play <Netflix id>`。公開測試內容與 `--fake` 不需要租約。`tools/nflease.py` 核准訊息的播放指令改成 `nfview play <id>`。 | hook 的單元測試至少有這些案例：`nfview play 123`、`nfview-rc play 123` 在沒有租約時擋下；`nfview play --fake`、`nfview test-play` 不需要租約，只要 `tools/headless.sh` 字首。全部通過。`nflease.py grant` 的核准訊息有 `nfview play`，沒有 `nfplay`。 | TD-ONEBIN-TOOLS |
| REQ-CLI-043 | `tools/hooks/display_guard.py` 的 Netflix 規則也比對真實帳號的瀏覽頁：`nfview browse` 與 `nfview-rc browse` 沒有 `--fake` 時，要租約。`nfview play <id>` 的 `<id>` 是公開測試內容時，不需要租約。經過 `tools/nflease.py run --` 執行的指令放行。 | 規則測試至少有這些案例，全部通過：(1) 擋下：`nfview browse`、`nfview-rc browse`、`nfview play 123`、`nfview-rc play 123`；(2) 放行（只要 `tools/headless.sh` 字首）：`nfview browse --fake tests/fixtures/browse`、`nfview test-play`、`nfview play --fake`；(3) 放行：在 `tools/nflease.py run --` 之後的 `nfview browse` 與 `nfview play 123`。 | TD-ONEBIN-TOOLS |
| REQ-CLI-042 | `docs/usage.md` 與 AGENTS.md 只教 `nfview`。`nfplay` 只出現在相容外殼的說明與登入資料目錄的路徑。AGENTS.md 由 coordinator 依 lead 列的行修改。 | 用 `rg -n nfplay docs/usage.md AGENTS.md` 搜尋。每 1 筆結果都是相容外殼的說明或目錄路徑。 | TD-ONEBIN-TOOLS |

## 決定紀錄

| 項目 | 決定 | 來源 |
|---|---|---|
| 版本與拆分 | 0.4.0。TD-ONEBIN-LOGIN、TD-ONEBIN-SPLIT、TD-ONEBIN-TOOLS 依序做 | lead 決定 57 |
| 指令去留 | `login` 到 nfview；mpv 的 `play`、`test-play` 移除；POC 指令到 `nfpoc`，release 不安裝 | lead 決定 57 |
| 目錄 | 0.4.0 沿用，REQ-CLI-021、022 刪除 | lead 決定 57 |
| 瀏覽頁的租約 | 真實帳號的 `browse`（沒有 `--fake`）與非測試內容的 `play` 都要租約，規則要有測試。這是現有的漏洞，TD-ONEBIN-TOOLS 一起修。合併前 qa 照 AGENTS.md 先申請租約 | lead 決定 57 補充 |
| 相容外殼 | shell 腳本，`login` 轉給 nfview，其他子指令結束碼 2。移除版本由 pm 決定，lead 建議 0.5.0 | lead 決定 57 |
