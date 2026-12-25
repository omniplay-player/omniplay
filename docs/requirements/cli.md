# 執行檔合併與改名需求（nfplay、nfview 併入 omniplay）

本文件寫出 nfplay 與 nfview 合併成一個執行檔的需求，每條都可驗收。來源是 coordinator 轉達的使用者決定（2026-12-14）。任務是 `tasks/backlog.md` 的 TD-ONEBIN 與 TD-RENAME，版本是 0.4.0。拆分照 lead 決定 58（取代決定 57 的拆分）。用詞與條目格式和 `docs/requirements/player.md` 相同。

## 前提

- 合併與改名後，使用者只需要 `omniplay`（第 6 節）。
- nfplay 的 mpv 播放指令（`play`、`test-play`）移除，連帶移除 libmpv 的程式。POC 測試指令（`test-license`、`test-decrypt`、`probe`、`bench`）移到開發用執行檔 `nfpoc`。
- 設定與資料目錄搬到 omniplay 名稱，舊路徑留符號連結（lead 決定 58，取代決定 57 的「不搬」），見第 6 節。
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
| REQ-CLI-001 | `nfview login` 取代 `nfplay login`，行為相同：提示要貼的 cookie 名稱，輸入不顯示，寫進登入資料檔（權限 600），再向網站驗證。 | `nfview` 的說明列出 `login`。執行 `nfview login`，兩個必填欄位都直接按 `Enter`，程序印出必填的錯誤，結束碼不是 0，登入資料檔沒有改變（用 `stat -c '%Y %s'` 比對）。review 檢查程式碼：輸入用不顯示的提示讀取，只寫進登入資料檔，不寫 log。選做：使用者用 `nfview-rc login` 登入 1 次，結果是 `OK`。 | TD-RENAME-CLI |
| REQ-CLI-002 | 登入失效的重新登入畫面（REQ-MSV-041）顯示的 Netflix 登入指令是 `omniplay login netflix`。M5 早於 TD-RENAME 合併時，先顯示 `nfview login`。 | 照 REQ-MSV-041 的方法開啟 Netflix 的重新登入畫面。畫面上的指令和當時的執行檔名稱相符。 | M5 |

## 2. 指令整理

| REQ-ID | 敘述 | 驗收條件 | 里程碑 |
|---|---|---|---|
| REQ-CLI-010 | `nfview` 的說明分 2 段。第 1 段只列使用者指令。第 2 段標「開發用」，列開發用指令。 | 執行 `nfview` 不帶參數與 `nfview --help`。第 1 段只有 `login`、`browse`、`play`。第 2 段的標題有「開發用」，列出 `catalog` 與所有 `test-*` 指令。 | TD-RENAME-CLI |
| REQ-CLI-011 | nfplay 的每個指令都有去處：`login` 到 `nfview login`；`play`、`test-play` 移除；`test-license`、`test-decrypt`、`probe`、`bench` 到 `nfpoc`。 | `src/bin/nfplay.rs` 不存在。`nfpoc` 不帶參數執行，說明列出 4 個 POC 指令，沒有 `login`、`play`、`test-play`。 | TD-ONEBIN-SPLIT |
| REQ-CLI-012 | 移除 mpv 播放的同時，移除 libmpv 的程式。nfview 的行為不變。 | `rg -n 'link\(name = "mpv"\)' src` 沒有結果。`ldd target/release/nfview` 與 `ldd target/release/nfpoc` 的輸出沒有 `mpv`。`tools/regress.sh` 全部 PASS。`cargo test` 只少掉已刪功能的測試，PR 列出清單。 | TD-ONEBIN-SPLIT |
| REQ-CLI-013 | release 不安裝 `nfpoc`。 | 照 REQ-CLI-040 的方法安裝到暫時目錄。安裝目錄與 `bin` 目錄沒有 `nfpoc`。 | TD-ONEBIN-TOOLS |

## 3. 設定與資料目錄

REQ-CLI-021、022 已刪除，編號不重用。目錄搬移改由第 6 節的 REQ-CLI-054、055、060 規定（lead 決定 58）。

| REQ-ID | 敘述 | 驗收條件 | 里程碑 |
|---|---|---|---|
| REQ-CLI-020 | 登入資料目錄的路徑不變。升級後，使用者不用重新登入，CDM 不用重新佈建。 | qa 在已登入的機器上，安裝新版後第一次執行 `nfview play <id>`。10 秒內開始播放，沒有登入提示。log 沒有 CDM 佈建的紀錄。 | TD-ONEBIN-TOOLS |
| REQ-CLI-063 | 用 `--fake` 執行的指令（例如 `browse --fake`、`play --fake`）與開發用的 `test-*` 指令（例如 `test-play`）不讀、不寫使用者真實的狀態檔（`handoff/DEF-FAKE-SERVICES-WRITE-lead.md`）。真實的狀態檔是：服務設定檔 `services.json`（含記住的設定檔，REQ-PRF-011）、`settings.json`（音量與靜音 REQ-PLAY-034、台灣用語 REQ-PLAY-059）、目錄快取、各服務的登入資料目錄。這些指令的 `services.json` 與 `settings.json` 改用假資料專用的目錄 `$XDG_CONFIG_HOME/omniplay/fake/`，檔名、格式、權限與寫法都和真實的檔相同。所以 REQ-PRF-010～013 用 `--fake` 的驗收照常可以做，驗收中的「服務設定檔」讀成這個目錄的 `services.json`。快取也改用假資料專用的目錄：目錄快取 `$XDG_CACHE_HOME/omniplay/fake/catalog`，海報快取 `$XDG_CACHE_HOME/omniplay/fake/posters`。`--cache-dir <dir>` 指定時，海報快取照指定的目錄。所以登入失效時顯示快取的假資料測試（`docs/usage.md` 4.10 節）照常可以做。真實的登入資料目錄不讀、不寫，也不讀檔案的修改時間。登入失效的重新登入畫面要檢查登入資料檔的修改時間時，改看 `$XDG_CONFIG_HOME/omniplay/fake/netflix/cookies.json` 與 `$XDG_CONFIG_HOME/omniplay/fake/disney/login.json`（lead 決定，issue #307）。理由：假資料的選擇不可以改掉使用者真實的設定。CDM 的狀態也是使用者真實的狀態，改用 `$XDG_DATA_HOME/omniplay/fake/cdm`。真實目錄的 CDM 狀態也會讓測試內容播不出來（lead 決定，`handoff/DEF-FAKE-SERVICES-WRITE-lead.md` 補充）。`test-*` 指令也照本條，因為 agent 常用 `test-play` 測試，不可以改到使用者的音量與台灣用語。REQ-PLAY-034、059 用 `test-play` 的驗收，讀寫的是 `$XDG_CONFIG_HOME/omniplay/fake/settings.json`。CDM 程式庫、字型這類不是使用者狀態的檔可以讀。目錄搬移（REQ-CLI-055）不在本條範圍。這些指令啟動時，stderr 印 1 行 `[fake] state dir=<目錄>`。 | 測試只用暫時的 `HOME`，`XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME` 都指向暫時的 `HOME` 下面，不碰真實目錄。先在暫時目錄的 `omniplay/` 放 1 個 `services.json`（記住設定檔 B）與 1 個 `settings.json`（音量 30，台灣用語關閉），記錄這 2 個檔的 sha256 與修改時間，再列出 3 個目錄下的所有檔案。(1) 執行 `tools/headless.sh ./target/release/omniplay browse --fake tests/fixtures/browse`，用 `NFVIEW_UI_SCRIPT` 在設定檔畫面選設定檔 A，播放 1 部假資料的片，把音量改成 70，切換台灣用語與靜音，再結束。真實的 2 個檔的 sha256 與修改時間不變。新的檔案只在 `$XDG_CONFIG_HOME/omniplay/fake/`、`$XDG_DATA_HOME/omniplay/fake/cdm` 與 `$XDG_CACHE_HOME/omniplay/fake/` 下面。目錄快取在 `fake/catalog`，海報快取在 `fake/posters`。真實的 `$XDG_DATA_HOME/omniplay/cdm`、`$XDG_CACHE_HOME/omniplay/catalog`、`$XDG_CACHE_HOME/omniplay/posters` 沒有新的檔案。加 `--cache-dir <暫時目錄>` 重做 1 次：海報快取在指定的目錄。stderr 有 `[fake] state dir=`。(2) 重做 (1) 的啟動：沒有沿用真實檔的設定檔 B，直接用上次選的 A（REQ-PRF-011）。播放時的音量是 70，不是 30。(3) 刪除 `$XDG_CONFIG_HOME/omniplay/fake/` 再啟動：出現設定檔畫面，音量是預設的 100。(4) `play --fake` 照 (1) 重做 1 次，真實的 2 個檔不變。(5) 照 `docs/usage.md` 4.10 節，設 `NFVIEW_FAKE_AUTH_EXPIRED` 開重新登入畫面。`touch` `fake/netflix/cookies.json`：畫面照 4.10 節反應。改成 `touch` 真實的 `omniplay/netflix/cookies.json`：畫面沒有反應。Disney+ 用 `fake/disney/login.json` 重做。(6) 執行 `tools/headless.sh ./target/release/omniplay test-play 20`，用按鍵把音量改成 70，切換台灣用語，再結束：真實的 2 個檔不變，`$XDG_CONFIG_HOME/omniplay/fake/settings.json` 的音量是 70，stderr 有 `[fake] state dir=`。 | DEF-FAKE-SERVICES-WRITE |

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

來源是使用者決定（coordinator 轉達，2026-12-14），任務是 `tasks/backlog.md` 的 TD-RENAME，版本是 0.4.0。lead 決定 58 把它拆成 TD-RENAME-CRATE、TD-RENAME-CLI、TD-RENAME-DIRS，工具與文件併入 TD-ONEBIN-TOOLS。GitHub repo 改名與工具裡寫死的 repo 名稱由 coordinator 處理，不在本節。本機目錄 `~/Projects/netflix-linux-poc` 暫不改。

使用者執行檔在 TD-ONEBIN-TOOLS 才改名為 `omniplay`（lead 決定 58 補充，issue #89）。在那之前，執行檔仍是 `nfview`，本節驗收中的 `omniplay` 用 `nfview` 執行。

和第 1～5 節的關係：TD-ONEBIN-TOOLS 合併後，第 1～5 節的 `nfview` 讀成 `omniplay`，`nfview login` 讀成 `omniplay login netflix`，`nfview browse` 讀成不帶子指令的 `omniplay`。

目錄搬移的對照（以 `XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME` 為準）：

| 舊路徑 | 新路徑 |
|---|---|
| `~/.config/nfview/` | `~/.config/omniplay/` |
| `~/.config/nfplay/`（cookie、MSL 金鑰） | `~/.config/omniplay/netflix/` |
| `~/.local/share/nfplay/`（含 `cdm`） | `~/.local/share/omniplay/` |
| `~/.cache/nfview/` | `~/.cache/omniplay/`。不搬，舊快取留著，重新下載 |

| REQ-ID | 敘述 | 驗收條件 | 里程碑 |
|---|---|---|---|
| REQ-CLI-061 | crate（package 與 lib）與原始碼目錄 `src/bin/nfview/` 改成 omniplay 名稱。使用者執行檔仍是 `nfview`。行為不變，log 字串不變。 | `Cargo.toml` 的 package 與 lib 名稱是 `omniplay`。`src/bin/omniplay/` 存在，`src/bin/nfview/` 不存在。`rg -n 'use nfplay::' src` 沒有結果。`cargo build --release` 產生 `target/release/nfview`。`tools/regress.sh` 不改任何指令，全部 PASS。 | TD-RENAME-CRATE |
| REQ-CLI-062 | 使用者執行檔改名為 `omniplay`，視窗標題與 app id 也改成 omniplay。`tools/regress.sh`、`tools/headless.sh`、hook 與 qa 腳本同時改用新名稱。 | `cargo build --release` 產生 `target/release/omniplay`，沒有 `target/release/nfview`。改名後的 `tools/regress.sh` 全部 PASS。review 檢查視窗標題與 app id 是 omniplay。 | TD-ONEBIN-TOOLS |
| REQ-CLI-050 | 產品只有 1 個使用者執行檔 `omniplay`。各服務是內部的來源模組，不拆成多個 player。`omniplay` 不帶參數開啟選片畫面，`omniplay browse` 是同義指令。其他使用者指令是 `play <網址或 id>` 與 `login <服務>`。說明照 REQ-CLI-010 分 2 段。 | 執行 `omniplay --help`。第 1 段列出不帶參數的用法、`browse`、`play <網址或 id>`、`login <服務>`。第 2 段標「開發用」，列出 `catalog` 與所有 `test-*`。用 `tools/headless.sh` 執行 `omniplay --fake tests/fixtures/browse` 與 `omniplay browse --fake tests/fixtures/browse`，各在 5 秒內出現選片畫面。 | TD-RENAME-CLI |
| REQ-CLI-051 | `omniplay play` 依網址選服務。目前認得 Netflix 的 `/watch/<id>` 與 `/title/<id>` 網址。只給數字 id 時當作 Netflix。不認得的網址印 1 行錯誤，結束碼 2。 | `cargo test` 至少有這些案例：`https://www.netflix.com/watch/123`、`https://www.netflix.com/title/123`、`123` 都得到 Netflix 與 id `123`；`https://example.com/x` 與 `abc` 得到錯誤。執行 `omniplay play https://example.com/x`，stderr 只有 1 行錯誤，結束碼 2。 | TD-RENAME-CLI |
| REQ-CLI-052 | `omniplay login <服務>` 取代 `nfview login`。目前只有 `netflix`。`omniplay login netflix` 的行為和 REQ-CLI-001 相同。沒給服務或服務不認得時，列出可用的服務，結束碼 2。 | 照 REQ-CLI-001 的驗收執行 `omniplay login netflix`，結果相同。執行 `omniplay login` 與 `omniplay login abc`，stderr 都列出 `netflix`，結束碼都是 2。 | TD-RENAME-CLI |
| REQ-CLI-059 | 給使用者的環境變數改成 `OMNIPLAY_` 開頭，例如 `OMNIPLAY_SUB_BG_OPACITY`。舊名稱（例如 `NFVIEW_SUB_BG_OPACITY`）到 TD-ONEBIN-RMSHELL 之前仍有效。新舊都設定時用新的。開發與測試用的環境變數（`NFVIEW_FAKE_*`、`NFVIEW_INJECT_*`、`NFVIEW_UI_SCRIPT` 等）不改名。 | 照 REQ-PLAY-056 的截圖方法各做 1 次：只設 `OMNIPLAY_SUB_BG_OPACITY=60`、只設 `NFVIEW_SUB_BG_OPACITY=60`，結果都同 REQ-PLAY-056 的 (2)。設 `OMNIPLAY_SUB_BG_OPACITY=0` 與 `NFVIEW_SUB_BG_OPACITY=60`，結果同 REQ-PLAY-056 的 (1)。`tools/regress.sh` 不改環境變數名稱，全部 PASS。 | TD-RENAME-CLI |
| REQ-CLI-054 | 設定與資料目錄改用 omniplay 名稱，照上面的對照表。使用者不用重新登入，CDM 不用重新佈建。服務設定檔與設定檔選擇（REQ-MSV-054、REQ-PRF-011）保留。快取目錄不搬。 | qa 在已登入的機器上，確認沒有正在播放的程序，再安裝 0.4.0 的 rc。第一次執行 `omniplay play <Netflix 網址>`，10 秒內開始播放，沒有登入提示。log 沒有 CDM 佈建的紀錄，有 `migrate` 的結果行。 | TD-RENAME-DIRS |
| REQ-CLI-055 | `omniplay` 的每個指令啟動時都先做搬移檢查，含相容外殼轉過來的執行。依對照表順序，新路徑不存在、舊路徑是真的目錄（不是符號連結）時，用同一檔案系統內的 `rename` 搬移，再在舊路徑建符號連結指向新路徑。播放器不複製、不讀檔案內容。權限不變。`--help` 與參數錯誤時印出的用法說明不觸發搬移。新舊路徑都存在時，用新路徑，stderr 印 1 行警告，不合併。`rename` 失敗時，繼續用舊路徑，stderr 印 1 行警告。log 只記結果，例如 `migrate config ok`、`migrate config skipped reason=...`。 | 用暫時目錄當 `HOME` 與 `XDG_*`，放假的檔案，不碰真的登入資料目錄。觸發方式擇一：swe 寫的單元或整合測試（暫時 `HOME` 與 `XDG_*`，呼叫啟動時的搬移函式），或設 `NFVIEW_UI_SCRIPT` 讓播放器立即按 `q`，再執行 `tools/headless.sh ./target/release/omniplay play --fake`。(1) 正常：觸發 1 次。新路徑有假檔案，權限 600 與 700 不變。舊路徑是符號連結，指向新路徑。log 有 `migrate ... ok`。(2) 再執行 1 次：不再搬移，log 沒有新的 `ok`。(3) 新舊都存在：用新路徑，stderr 有 1 行警告，兩邊的檔案都不變。(4) `rename` 失敗：把舊路徑的上層設成唯讀，stderr 有 1 行警告，程序用舊路徑繼續，舊路徑仍是真的目錄。(5) 經 `nfview` 外殼執行，也觸發搬移。(6) 搬移後用 v0.3.0 的執行檔經舊路徑讀假檔案，讀得到。(7) 執行 `omniplay --help` 與 `omniplay play`（缺參數），新路徑不出現，舊路徑仍是真的目錄。 | TD-RENAME-DIRS |
| REQ-CLI-060 | `nfpoc` 不搬移。路徑規則：新路徑存在就用新的；否則舊路徑存在就用舊的；都沒有就用新的。 | `cargo test` 或暫時目錄測試 3 種情況：只有新路徑、只有舊路徑、都沒有。`nfpoc` 用的路徑符合規則，舊路徑沒有變成符號連結。 | TD-RENAME-DIRS |
| REQ-CLI-053 | 0.4.0 保留 `nfview`、`nfview-rc` 相容外殼，0.5.0 移除。`nfview` 外殼印 1 行改用 `omniplay` 的提示，再用相同參數執行 `omniplay`，結束碼相同。`nfplay login` 外殼執行 `omniplay login netflix`。`nfplay` 其他子指令照 REQ-CLI-030 提示後結束碼 2。 | 執行 `nfview login netflix` 與 `omniplay login netflix`，stderr 除了第 1 行提示，其餘輸出相同。用 `tools/headless.sh` 執行 `nfview browse --fake tests/fixtures/browse`，stderr 有提示，5 秒內出現選片畫面。執行 `nfview play https://example.com/x`，結束碼 2，和 omniplay 相同。執行 `nfplay login`，出現 Netflix 的登入提示。 | TD-ONEBIN-TOOLS |
| REQ-CLI-056 | release 安裝到 `~/.local/opt/omniplay/<版本>/`，連結是 `~/.local/bin/omniplay` 與 `~/.local/bin/omniplay-rc`。0.4.0 另裝 `nfview`、`nfview-rc`、`nfplay`、`nfplay-rc` 相容外殼。已安裝在 `~/.local/opt/nfplay/` 的舊版不搬。 | 照 REQ-CLI-040 的方法安裝到暫時目錄。`omniplay-rc` 指向新版。4 個相容外殼都是 shell 腳本，不是 ELF 執行檔。安裝目錄沒有 `nfpoc`。舊的 `~/.local/opt/nfplay/` 內容不變。 | TD-ONEBIN-TOOLS |
| REQ-CLI-057 | 租約規則（REQ-CLI-043）改比對 omniplay，也比對外殼名稱。不帶參數的 `omniplay`、`omniplay browse`（含 `-rc`）沒有 `--fake` 時要租約。`omniplay play <網址或 id>` 不是公開測試內容時要租約。 | 規則測試至少有這些案例，全部通過：(1) 擋下：`omniplay`、`omniplay-rc`、`omniplay browse`、`omniplay play 123`、`nfview play 123`、`nfview-rc browse`；(2) 放行（只要 `tools/headless.sh` 字首）：`omniplay --fake tests/fixtures/browse`、`omniplay test-play`；(3) 放行：在 `tools/nflease.py run --` 之後的 `omniplay` 與 `omniplay play 123`。 | TD-ONEBIN-TOOLS |
| REQ-CLI-058 | `docs/usage.md` 與 `tools/headless.sh`、`tools/regress.sh`、`tools/measure.sh` 的範例與預設路徑改用 `omniplay`。`nfview`、`nfplay` 只出現在相容外殼的說明、舊路徑與開發用環境變數。AGENTS.md 由 coordinator 依 lead 列的行修改。 | 用 `rg -n 'nfview\b|nfplay\b' docs/usage.md tools/headless.sh tools/regress.sh tools/measure.sh` 搜尋，每 1 筆結果都是上述例外。 | TD-ONEBIN-TOOLS |

## 7. 圖示與桌面項目

來源是使用者選定的 icon「Orbit 軌道・藍色版」（`handoff/USER-BRAND-ORBIT.md`），原稿在 `docs/brand/orbit/blue/`。banner 目前沒有用到的地方，本節不套用。圖示是 BRAND-ICONS 的原創設計，不含任何服務的名稱、標誌與配色。

| REQ-ID | 敘述 | 驗收條件 | 里程碑 |
|---|---|---|---|
| REQ-CLI-064 | repo 有 6 種尺寸的 PNG 圖示：16、32、48、64、128、256 px，都是正方形、RGBA。16 與 32 px 從 `icon-small.svg` 轉換，48 px 以上從 `icon.svg` 轉換，原稿都在 `docs/brand/orbit/blue/`。轉換用 `rsvg-convert`，PNG 放進 repo。repo 有 1 個腳本重新產生這 6 個檔，放的位置由 lead 決定。程式執行時不轉換 SVG，不加新的相依套件。原稿改了以後，重新執行腳本，再 commit PNG。 | (1) 用 `file` 或 `identify` 檢查 6 個 PNG：尺寸和檔名相同，是 RGBA。(2) 執行產生腳本，6 個檔和 repo 中的檔相同（sha256 相同）。(3) review 檢查：`Cargo.toml` 沒有新的相依套件，程式沒有呼叫 SVG 轉換。 | BRAND-ORBIT |
| REQ-CLI-065 | omniplay 開的每個視窗都設 app id `omniplay` 與視窗圖示：`browse`、不帶參數的 `omniplay`、`play`、`test-*`。`omniplay-rc` 也用同一個 app id。視窗圖示用 REQ-CLI-064 的 PNG，在 build 時放進執行檔，沒有安裝 `.desktop` 檔時也有圖示（桌面環境支援時）。REQ-CLI-062 已規定 app id 是 omniplay，但程式還沒有設（lead 查程式），本條補上。Wayland 的桌面環境依 app id 找 `.desktop` 檔與圖示主題，所以要配合 REQ-CLI-066。設 `NFVIEW_UI_LAYOUT=1` 時，開視窗時 log 印 1 行 `[ui] window app_id=omniplay icon=<寬>x<高>`。程式在建立視窗的設定時印出這行，驗收只看 log 的內容。 | 設 `NFVIEW_UI_LAYOUT=1`，各執行 1 次，開視窗 3 秒後結束：`tools/headless.sh ./target/release/omniplay browse --fake tests/fixtures/browse`、`tools/headless.sh ./target/release/omniplay test-play 5`。(1) 每次的 log 都有 `[ui] window app_id=omniplay`，`icon=` 的尺寸是 REQ-CLI-064 的 1 種。(2) review 檢查程式：開視窗的每個地方都設 app id 與圖示，用的是同 1 個函式或常數。 | BRAND-ORBIT |
| REQ-CLI-066 | repo 有 `omniplay.desktop`。內容：`Type=Application`、`Name=omniplay`、`Icon=omniplay`、`Exec` 是 `~/.local/bin/omniplay` 展開後的絕對路徑、`Terminal=false`、`StartupWMClass=omniplay`、`Categories=AudioVideo;Video;Player;`。`Name` 與 `Comment` 不寫任何服務的名稱。安裝者是 Linux tar.gz 裡的 `install.sh`（lead 決定 206，取代原本的 `tools/release.py` rc 與 promote，決定 203 已刪掉這 2 個指令）。tar.gz 含 `omniplay.desktop`、`icons/` 的 6 個 PNG 與 `install.sh`。`install.sh` 安裝 8 個檔：執行檔放到 `~/.local/bin/omniplay`，`.desktop` 放到 `$XDG_DATA_HOME/applications/`，6 個 PNG 放到 `$XDG_DATA_HOME/icons/hicolor/<尺寸>x<尺寸>/apps/omniplay.png`。沒有設 `XDG_DATA_HOME` 時用 `~/.local/share`。安裝時把 `.desktop` 的 `Exec` 改成執行檔實際的絕對路徑。重複執行的結果相同，只覆寫這 8 個檔，不改其他檔。快取工具產生的快取檔除外。有 `gtk-update-icon-cache` 或 `update-desktop-database` 時執行，沒有時略過，不算失敗。只用 POSIX sh，不用 root，不寫 `~/.local` 與 `$XDG_DATA_HOME` 以外的地方。 | (1) `desktop-file-validate omniplay.desktop` 沒有錯誤。(2) CI 的 linux job 用暫時的 `HOME` 與 `XDG_DATA_HOME` 執行 tar.gz 的 `install.sh` 2 次：執行檔與 7 個檔都在上面的位置，`.desktop` 與 PNG 的內容和 repo 相同（`Exec` 那 1 行除外），`Exec` 是暫時 `HOME` 下執行檔的絕對路徑。安裝後的 `.desktop` 通過 `desktop-file-validate`。2 次的結果相同。暫時目錄沒有其他新的檔案，`gtk-update-icon-cache` 與 `update-desktop-database` 產生的快取檔除外。(3) review 檢查 `install.sh`：開頭是 `#!/bin/sh`，沒有 bash 專用語法，沒有 `sudo`，寫入的路徑都在 `$HOME/.local` 或 `$XDG_DATA_HOME` 之下。(4) 選做，不擋 Done（lead 確認）：使用者下次正常開 omniplay 時，順便看工作列與視窗的圖示是 Orbit 藍色版。不另外請使用者驗收。agent 不截桌面的圖。 | BRAND-ORBIT、TD-LINUX-DESKTOP |

## 決定紀錄

| 項目 | 決定 | 來源 |
|---|---|---|
| 版本與拆分 | 0.4.0。TD-RENAME-CRATE 先做。之後 TD-RENAME-CLI（取代 TD-ONEBIN-LOGIN）、TD-ONEBIN-SPLIT、TD-RENAME-DIRS，最後 TD-ONEBIN-TOOLS。外殼與舊名稱在 TD-ONEBIN-RMSHELL（0.5.0）移除 | lead 決定 58（取代決定 57 的拆分） |
| 指令去留 | `login` 到 nfview；mpv 的 `play`、`test-play` 移除；POC 指令到 `nfpoc`，release 不安裝 | lead 決定 57 |
| 目錄 | 搬移：同一檔案系統內 `rename`，舊路徑留符號連結，快取不搬。每個 omniplay 指令啟動時檢查，`nfpoc` 只做路徑回退 | lead 決定 58（取代決定 57 的「不搬」） |
| 瀏覽頁的租約 | 真實帳號的 `browse`（沒有 `--fake`）與非測試內容的 `play` 都要租約，規則要有測試。這是現有的漏洞，TD-ONEBIN-TOOLS 一起修。合併前 qa 照 AGENTS.md 先申請租約 | lead 決定 57 補充 |
| 相容外殼 | shell 腳本，`login` 轉給 nfview，其他子指令結束碼 2。移除版本由 pm 決定，lead 建議 0.5.0 | lead 決定 57 |
| 執行檔改名的時機 | TD-RENAME-CRATE 只改 crate、lib 與原始碼目錄，執行檔維持 `nfview`。執行檔、視窗標題、app id 在 TD-ONEBIN-TOOLS 改（REQ-CLI-062）。理由：regress、headless、hook、qa 腳本都依賴執行檔名稱。`--help` 與用法說明不觸發搬移 | lead 決定 58 補充（issue #89） |
| 改名為 omniplay | 單一入口 `omniplay`，各服務是內部來源模組。`nfview` 相容外殼 0.4.0 保留、0.5.0 移除。給使用者的環境變數改成 `OMNIPLAY_`，開發用的不改，log 字串不改 | 使用者決定（coordinator 轉達）、pm（backlog TD-RENAME 列）、lead 決定 58 |
| `catalog` 的位置 | `catalog` 列在說明的「開發用」段，不列在使用者指令段。REQ-CLI-010 與 050 一致 | lead（9fd1669，issue #123） |
| `--fake` 不碰真實的狀態檔 | `--fake` 的 `services.json`、`settings.json` 改用 `omniplay/fake/` 目錄，不寫真實的檔、目錄快取與登入資料。用專用目錄而不是只放記憶體，因為 REQ-PRF-010～013 的驗收要用 `--fake` 檢查重新啟動後的記憶。CDM 狀態改用 `omniplay/fake/cdm`。快取改用 `$XDG_CACHE_HOME/omniplay/fake/catalog`、`fake/posters`，登入失效只看 `fake/` 下登入資料檔的修改時間（issue #307）。`test-*` 指令也照同樣的規則（REQ-CLI-063，lead 決定） | lead（`handoff/DEF-FAKE-SERVICES-WRITE-lead.md`，design-3 用假資料改到真實的 `services.json`）、sa |
| 圖示與桌面項目 | 用使用者選定的 Orbit 藍色版。PNG 6 種尺寸放 repo，不在執行時轉 SVG。所有視窗設 app id `omniplay` 與圖示。`.desktop` 與圖示由 `tools/release.py` 安裝到 `$XDG_DATA_HOME`。banner 不套用（REQ-CLI-064～066） | 使用者（lead 轉達，`handoff/USER-BRAND-ORBIT.md`）、lead |
| 桌面項目與圖示的安裝者 | 決定 203 刪掉 `release.py` 的 rc 與 promote 後，改由 Linux tar.gz 的 `install.sh` 安裝執行檔、`.desktop` 與 6 個 PNG。只用 POSIX sh，不用 root，CI 用暫時的 `HOME` 執行 2 次（REQ-CLI-066，TD-LINUX-DESKTOP） | lead 決定 206 |
