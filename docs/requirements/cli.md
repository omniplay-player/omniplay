# 執行檔合併與改名需求（nfplay、nfview 併入 omniplay）

本文件寫出 nfplay 與 nfview 合併成一個執行檔的需求，每條都可驗收。來源是 coordinator 轉達的使用者決定（2026-12-14）。任務是 `tasks/backlog.md` 的 TD-ONEBIN，版本是 0.4.0。lead 決定 57 把它拆成 TD-ONEBIN-LOGIN、TD-ONEBIN-SPLIT、TD-ONEBIN-TOOLS 3 個任務，依序做。用詞與條目格式和 `docs/requirements/player.md` 相同。

## 前提

- 合併後，使用者只需要 `nfview`。
- nfplay 的 mpv 播放指令（`play`、`test-play`）移除，連帶移除 libmpv 的程式。POC 測試指令（`test-license`、`test-decrypt`、`probe`、`bench`）移到開發用執行檔 `nfpoc`。
- 設定與資料目錄：TD-ONEBIN 沿用（lead 決定 57）。TD-RENAME 改成 omniplay 名稱並相容舊目錄，見第 6 節。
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
| REQ-CLI-002 | 登入失效的重新登入畫面（REQ-MSV-041）顯示的 Netflix 登入指令是 `omniplay login netflix`。M5 早於 TD-RENAME 合併時，先顯示 `nfview login`。 | 照 REQ-MSV-041 的方法開啟 Netflix 的重新登入畫面。畫面上的指令和當時的執行檔名稱相符。 | M5 |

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

## 6. 改名為 omniplay

來源是使用者決定（coordinator 轉達，2026-12-14），任務是 `tasks/backlog.md` 的 TD-RENAME，版本是 0.4.0。拆分、和 TD-ONEBIN 子任務的合併方式由 lead 決定，里程碑暫寫 TD-RENAME。GitHub repo 改名與工具裡寫死的 repo 名稱由 coordinator 處理，不在本節。本機目錄 `~/Projects/netflix-linux-poc` 暫不改。

和第 1～5 節的關係：TD-RENAME 合併後，第 1～5 節的 `nfview` 讀成 `omniplay`，`nfview login` 讀成 `omniplay login netflix`，`nfview browse` 讀成不帶子指令的 `omniplay`。TD-RENAME 合併前完成的任務照原本的名稱驗收。

| REQ-ID | 敘述 | 驗收條件 | 里程碑 |
|---|---|---|---|
| REQ-CLI-050 | 產品只有 1 個執行檔 `omniplay`。各服務是內部的來源模組，不拆成多個 player。使用者指令有 3 種：`omniplay`（選片畫面）、`omniplay play <網址>`、`omniplay login <服務 id>`。說明照 REQ-CLI-010 分 2 段。 | 執行 `omniplay --help`。第 1 段列出不帶子指令的用法、`play <網址>`、`login <服務 id>`，與 lead 定的其他使用者指令。第 2 段標「開發用」。用 `tools/headless.sh` 執行 `omniplay --fake tests/fixtures/browse`，5 秒內出現選片畫面。 | TD-RENAME |
| REQ-CLI-051 | `omniplay play <網址>` 依網址的主機名稱選服務。不認得的網址印出錯誤與支援的服務，結束碼不是 0。 | `cargo test` 至少有這些案例：Netflix 的 `/watch/<id>` 網址選 `netflix`；Disney+ 的網址選 `disney`；其他主機名稱回傳錯誤。執行 `omniplay play https://example.com/x`，stderr 有錯誤與服務清單，結束碼不是 0。 | TD-RENAME |
| REQ-CLI-052 | `omniplay login <服務 id>` 取代 `nfview login`。`omniplay login netflix` 的行為和 REQ-CLI-001 相同。不認得的服務 id 印出支援的服務 id，結束碼不是 0。 | 照 REQ-CLI-001 的驗收執行 `omniplay login netflix`，結果相同。執行 `omniplay login abc`，stderr 列出 `netflix`，結束碼不是 0。 | TD-RENAME |
| REQ-CLI-053 | 0.4.0 保留 `nfview` 相容外殼，0.5.0 移除。執行 `nfview <指令>` 時，stderr 先印 1 行改用 `omniplay` 的提示，再執行對應的 omniplay 指令，結束碼相同。`nfplay` 相容外殼（REQ-CLI-030）改成指向 omniplay。 | 執行 `nfview login`，stderr 第一行是改用 `omniplay login netflix` 的提示，接著出現登入提示。用 `tools/headless.sh` 執行 `nfview browse --fake tests/fixtures/browse`，stderr 有提示，5 秒內出現選片畫面。`nfplay login` 的提示寫 `omniplay login netflix`。 | TD-RENAME |
| REQ-CLI-054 | 設定、資料、快取目錄改用 omniplay 名稱：`$XDG_CONFIG_HOME/omniplay/`、`$XDG_DATA_HOME/omniplay/`、`$XDG_CACHE_HOME/omniplay/`。舊目錄（`~/.config/nfplay/`、`$XDG_DATA_HOME/nfplay/cdm/`、`~/.config/nfview/`、`$XDG_CACHE_HOME/nfview/`）存在時，播放器沿用舊目錄或自動搬移，做法由 lead 決定。使用者不用重新登入，CDM 不用重新佈建。 | qa 在已登入的機器上，安裝新版後第一次執行 `omniplay play <Netflix 網址>`。10 秒內開始播放，沒有登入提示。log 沒有 CDM 佈建的紀錄。服務設定檔與設定檔選擇（REQ-MSV-054、REQ-PRF-011）保留。 | TD-RENAME |
| REQ-CLI-055 | 如果 lead 決定自動搬移：播放器在啟動時搬移 1 次。先複製，確認新目錄的檔案和舊目錄相同，再使用新目錄。檔案權限保留（檔案 600、目錄 700）。0.4.0 不刪除舊目錄，上一版的 rc 仍然可以用。搬移失敗時繼續用舊目錄，stderr 印警告。log 只記搬移結果，不記檔案內容。 | 用暫時目錄當 `HOME` 與 `XDG_*`，放入假的 `cookies.json`、假的 CDM 檔案與假的 `services.json`。執行 `omniplay --help` 以外的 1 個指令（lead 指定）。新目錄的檔案和假檔案逐位元相同，權限相同，舊目錄仍在。再執行 1 次，不再搬移。把新目錄的上層設成唯讀再重做，stderr 有警告，程序用舊目錄繼續。如果 lead 決定沿用舊目錄，本條目不適用。 | TD-RENAME |
| REQ-CLI-056 | crate 名稱是 `omniplay`。release 安裝到 `~/.local/opt/omniplay/`，連結是 `~/.local/bin/omniplay` 與 `~/.local/bin/omniplay-rc`。0.4.0 另裝 `nfview`、`nfview-rc`、`nfplay`、`nfplay-rc` 相容外殼。 | `Cargo.toml` 的 `name` 是 `omniplay`。照 REQ-CLI-040 的方法安裝到暫時目錄。`omniplay-rc` 指向新版。4 個相容外殼都是 shell 腳本，不是 ELF 執行檔。安裝目錄沒有 `nfpoc`。 | TD-RENAME |
| REQ-CLI-057 | 租約規則（REQ-CLI-043）改比對 omniplay：不帶子指令的 `omniplay` 與 `omniplay-rc` 沒有 `--fake` 時要租約；`omniplay play <網址>` 的網址不是公開測試內容時要租約。經過相容外殼的同樣指令也要租約。 | 規則測試至少有這些案例，全部通過：(1) 擋下：`omniplay`、`omniplay-rc`、`omniplay play <Netflix 網址>`、`nfview play 123`；(2) 放行（只要 `tools/headless.sh` 字首）：`omniplay --fake tests/fixtures/browse`、`omniplay test-play`；(3) 放行：在 `tools/nflease.py run --` 之後的 `omniplay` 與 `omniplay play <Netflix 網址>`。 | TD-RENAME |
| REQ-CLI-058 | `docs/usage.md` 與 AGENTS.md 只教 `omniplay`。`nfview`、`nfplay` 只出現在相容外殼的說明與舊目錄的路徑。介面與說明上的產品名稱是 omniplay，不含服務的商標。 | 用 `rg -n 'nfview|nfplay' docs/usage.md AGENTS.md` 搜尋，每 1 筆結果都是相容外殼的說明或舊目錄路徑。review 檢查視窗標題與說明文字，產品名稱是 omniplay。 | TD-RENAME |

## 決定紀錄

| 項目 | 決定 | 來源 |
|---|---|---|
| 版本與拆分 | 0.4.0。TD-ONEBIN-LOGIN、TD-ONEBIN-SPLIT、TD-ONEBIN-TOOLS 依序做 | lead 決定 57 |
| 指令去留 | `login` 到 nfview；mpv 的 `play`、`test-play` 移除；POC 指令到 `nfpoc`，release 不安裝 | lead 決定 57 |
| 目錄 | 0.4.0 沿用，REQ-CLI-021、022 刪除 | lead 決定 57 |
| 瀏覽頁的租約 | 真實帳號的 `browse`（沒有 `--fake`）與非測試內容的 `play` 都要租約，規則要有測試。這是現有的漏洞，TD-ONEBIN-TOOLS 一起修。合併前 qa 照 AGENTS.md 先申請租約 | lead 決定 57 補充 |
| 相容外殼 | shell 腳本，`login` 轉給 nfview，其他子指令結束碼 2。移除版本由 pm 決定，lead 建議 0.5.0 | lead 決定 57 |
| 改名為 omniplay | 單一入口 `omniplay`，各服務是內部來源模組。`nfview` 相容外殼 0.4.0 保留、0.5.0 移除。目錄改名並相容舊目錄，沿用或搬移由 lead 重新決定（取代決定 57 的「0.4.0 不搬」） | 使用者決定（coordinator 轉達）、pm（backlog TD-RENAME 列） |
