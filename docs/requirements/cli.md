# 執行檔合併需求（nfplay 併入 nfview）

本文件寫出 nfplay 與 nfview 合併成一個執行檔的需求，每條都可驗收。來源是 coordinator 轉達的使用者決定（2026-12-14）。任務是 `tasks/backlog.md` 的 TD-ONEBIN，版本由 lead 決定（暫定 0.4.0）。用詞與條目格式和 `docs/requirements/player.md` 相同。

## 前提

- 合併後，使用者只需要 `nfview`。
- nfplay 的 mpv 播放與 POC 測試指令改成開發用或移除，由 lead 決定。
- 設定與資料目錄沿用或搬移由 lead 決定。不管哪一種，使用者都不用重新登入，CDM 也不用重新佈建。
- 驗收不讀、不印真實的 cookie 與 MSL 金鑰。目錄搬移的驗收用暫時目錄與假檔案。

## 用詞

| 詞 | 意思 |
|---|---|
| 舊目錄 | `~/.config/nfplay/`（cookie、MSL 金鑰）與 `$XDG_DATA_HOME/nfplay/cdm/`（CDM 裝置憑證） |
| 相容外殼 | 過渡期保留的 `nfplay` 指令。它印出改用 `nfview` 的提示，再執行對應的 `nfview` 指令 |
| 使用者指令 | 使用者會用到的指令：`login`、`play`、`browse`，與 lead 定的其他指令 |

## 1. 登入

| REQ-ID | 敘述 | 驗收條件 | 里程碑 |
|---|---|---|---|
| REQ-CLI-001 | `nfview login` 取代 `nfplay login`，行為相同：提示要貼的 cookie 名稱，輸入不顯示，寫進登入資料檔（權限 600），再向網站驗證。 | `nfview` 的說明列出 `login`。執行 `nfview login`，兩個必填欄位都直接按 `Enter`，程序印出必填的錯誤，結束碼不是 0，登入資料檔沒有改變（用 `stat -c '%Y %s'` 比對）。review 檢查程式碼：輸入用不顯示的提示讀取，只寫進登入資料檔，不寫 log。選做：使用者用 `nfview-rc login` 登入 1 次，結果是 `OK`。 | TD-ONEBIN |
| REQ-CLI-002 | 登入失效的重新登入畫面（REQ-MSV-041）顯示的 Netflix 登入指令是 `nfview login`。 | 照 REQ-MSV-041 的方法開啟 Netflix 的重新登入畫面。畫面上的指令是 `nfview login`。 | TD-ONEBIN |

## 2. 指令整理

| REQ-ID | 敘述 | 驗收條件 | 里程碑 |
|---|---|---|---|
| REQ-CLI-010 | `nfview` 的說明先列使用者指令。開發用指令不和使用者指令混在一起，放在 lead 定的位置（另一段說明或開發用子指令），或移除。 | 執行 `nfview` 不帶參數與 `nfview --help`。輸出的第一段只有使用者指令。開發用指令照 lead 的決定出現在另一段，或不存在。 | TD-ONEBIN |
| REQ-CLI-011 | nfplay 的 mpv 播放與 POC 測試指令照 lead 的決定移到 `nfview` 的開發用位置，或移除。移除的指令在決定紀錄列出。 | 對照 lead 的決定，每個 nfplay 指令都有去處：`nfview` 的指令、開發用指令，或列在決定紀錄的移除清單。 | TD-ONEBIN |

## 3. 設定與資料目錄

| REQ-ID | 敘述 | 驗收條件 | 里程碑 |
|---|---|---|---|
| REQ-CLI-020 | 升級後，使用者不用重新登入，CDM 不用重新佈建。 | qa 在已登入的機器上，安裝新版後第一次執行 `nfview play <id>`。10 秒內開始播放，沒有登入提示。log 沒有 CDM 佈建的紀錄。 | TD-ONEBIN |
| REQ-CLI-021 | 如果 lead 決定搬移目錄：播放器在啟動時搬移 1 次。先複製，確認新目錄的檔案和舊目錄相同，再使用新目錄。檔案權限保留（檔案 600、目錄 700）。搬移失敗時繼續用舊目錄，stderr 印警告。log 只記搬移結果，不記檔案內容。 | 用暫時目錄當 `HOME` 與 `XDG_*`，放入假的 `cookies.json` 與假的 CDM 檔案。執行 `nfview` 1 次。新目錄的檔案和假檔案逐位元相同，權限相同。再執行 1 次，不再搬移。把新目錄設成唯讀再重做，stderr 有警告，程序用舊目錄繼續。如果 lead 決定沿用舊目錄，本條目不適用。 | TD-ONEBIN |
| REQ-CLI-022 | 搬移後，舊版的 `nfplay-rc` 與 `nfview-rc` 仍然可以用舊目錄播放，直到 pm 定的版本移除舊目錄的支援。 | 搬移後執行上一版的 `nfview-rc test-play`（用 `tools/headless.sh`）。正常播放，沒有登入提示。如果沿用舊目錄，本條目不適用。 | TD-ONEBIN |

## 4. 相容外殼

| REQ-ID | 敘述 | 驗收條件 | 里程碑 |
|---|---|---|---|
| REQ-CLI-030 | 過渡期保留 `nfplay` 相容外殼。執行 `nfplay <指令>` 時，stderr 先印「請改用 `nfview <指令>`」，再執行對應的 `nfview` 指令，結束碼相同。已移除的指令印出提示後結束，結束碼不是 0。移除相容外殼的版本由 pm 決定。 | 執行 `nfplay login`，stderr 第一行是改用 `nfview login` 的提示，接著出現登入提示。執行 1 個已移除的指令，stderr 有提示，結束碼不是 0。 | TD-ONEBIN |

## 5. 工具與文件

| REQ-ID | 敘述 | 驗收條件 | 里程碑 |
|---|---|---|---|
| REQ-CLI-040 | `tools/release.py` 安裝 `nfview` 與 `~/.local/bin/nfview-rc`。過渡期另裝相容外殼的 `nfplay` 與 `nfplay-rc`。 | 設 `NFPLAY_RELEASE_ROOT`（或 lead 改的名稱）到暫時目錄，執行 `release.py` 的安裝步驟。`nfview-rc` 指向新版。過渡期 `nfplay-rc` 指向相容外殼，過渡期結束後不存在。 | TD-ONEBIN |
| REQ-CLI-041 | `tools/nflease.py` 與 `tools/hooks/display_guard.py` 的指令比對涵蓋 `nfview` 的 Netflix 播放（`play <id>` 與 `browse` 的播放），過渡期也涵蓋 `nfplay`。`--fake` 與測試內容不算 Netflix 播放。 | hook 的單元測試至少有這些案例：`nfview play 123`、`nfview-rc play 123`、`nfplay play 123` 在沒有租約時擋下；`nfview play --fake`、`nfview test-play` 不需要租約，只要 `tools/headless.sh` 字首。全部通過。 | TD-ONEBIN |
| REQ-CLI-042 | `docs/usage.md` 與 AGENTS.md 只教 `nfview`。`nfplay` 只出現在過渡期說明與舊目錄的路徑。 | 用 `rg -n nfplay docs/usage.md AGENTS.md` 搜尋。每 1 筆結果都是過渡期說明或目錄路徑。 | TD-ONEBIN |
