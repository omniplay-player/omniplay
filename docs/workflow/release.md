# 出版

2026-12-25 決定 203 起：不切 release 分支、不出 rc、不鎖 main。出版直接在 main 的 commit（CI 全部通過）打 `vX.Y.Z` tag，版號持續遞增。
決定 191 起：打包只在 CI 做，release.py 不在本機 build。切線、rc、promote 的程式與測試已刪除。舊流程見 git 歷史。

## 角色

| 角色 | 做 |
|---|---|
| pm | 寫 `docs/changelog.md` 的 `## vX.Y.Z` 段落、依 qa 結果判定 Done 或 Redo |
| platform-merge | 執行 `tools/release.py publish` 與 `attach` |
| qa-p | 用 Release 的 Arch 版實測，報告寫明版本。pm 起動（決定 260，`docs/process/autoflow.md` 第 4.6 節） |
| qa | 檢查 Release 的 Ubuntu 版，報告寫明版本 |

## 持續出版

只有 platform-merge 執行。

1. 確認 main 的 CI 狀態符合下面第 3 點的規則。
2. 執行 `python3 -I tools/release.py publish X.Y.Z`。
3. 工具檢查下列各項。任何一項不成立就停止，不改檔，不打 tag。
   - 目前在 main，沒有未提交的修改，commit 是 main 的最新 commit。
   - CI 全部成功。工具從最新 commit 往前找（最多 50 個），找到最近 1 個 check runs 全部成功的 commit。這個 commit 到最新 commit 之間只改了 `docs/`、`tasks/`、`handoff/` 底下的檔時，算通過。改到其他檔時，最新 commit 本身的 CI 要全部成功。
   - `X.Y.Z` 大於最新的 `v*` 正式 tag。
   - `Cargo.toml` 的版號有 `-dev` 時（例如 `0.20.0-dev`），去掉 `-dev` 取核心版號。`X.Y.Z` 要大於或等於核心版號。例：可以出 `0.20.0`，不可以出 `0.19.1`。
   - `Cargo.toml` 的版號沒有 `-dev` 時，`X.Y.Z` 要大於它。
4. 工具把 `Cargo.toml` 的 version 改成 `X.Y.Z`（`Cargo.lock` 跟著更新）並 commit，打 `vX.Y.Z` tag，push main 與 tag。
5. 工具不在本機 build。它用 `gh run watch` 等版號 commit 的 `build.yml` 跑完，最多等 60 分鐘。
6. CI 成功後，工具下載 CI 的產物，附到 GitHub Release，最後印出版號、tag、Release 網址。platform-merge 通知 lead。

### 出版驗收

出版完成後，qa-p 與 qa 用 Release 的檔案做下面的檢查（lead 決定 207、211、260）。Arch 版由 qa-p 做，Ubuntu 版由 qa 做。結果寫在 `docs/qa/` 的報告，報告寫明版本。

Arch 版（qa-p，本機是 CachyOS，實播。`tools/qa_run.py` 執行第 2～3 點）：

1. 從 Release 下載 `omniplay-vX.Y.Z-x86_64-arch.tar.gz`，解開到暫時的目錄。
2. 用暫時的 HOME 執行解開的 `install.sh`。
3. 用安裝的 `omniplay` 播 1 部 YouTube 影片 20 秒，不登入。指令加 `tools/headless.sh` 字首。
4. 播放要有畫面與聲音，結束碼是 0。

Ubuntu 版（qa，容器檢查，不實播）：

1. 從 Release 下載 `omniplay-vX.Y.Z-x86_64-ubuntu.tar.gz`，解開到暫時的目錄。
2. 在 podman 的 Ubuntu 容器內安裝 libav 與 WebKitGTK 4.1 的套件，檢查 3 項。
3. `ldd omniplay` 與 `ldd omniplay-ytbg` 都沒有 `not found`。
4. `omniplay --version` 印出版號。
5. `omniplay-ytbg` 存在。

失敗時，qa 通知 lead 與 pm。qa-p 的結果由工具通知 pm，FAIL 時 pm 通知 lead。pm 把修正排在本機佇列最前面。

### Release 的 5 個檔

| 檔名 | 來源（CI artifact） |
|---|---|
| `omniplay-vX.Y.Z-x86_64-ubuntu.tar.gz` | `omniplay-linux-tar`：Ubuntu job 的產物，動態連結 Ubuntu 的 libav |
| `omniplay-vX.Y.Z-x86_64-arch.tar.gz` | `omniplay-arch-tar`：arch job 的產物，動態連結 Arch 的 libav。內容和 Ubuntu 版相同 |
| `omniplay-windows-X.Y.Z.exe` | `omniplay-windows` |
| `omniplay-windows-X.Y.Z.zip` | `omniplay-windows-zip` |
| `SHA256SUMS` | 上面 4 個檔的雜湊，共 4 行 |

artifact 只保留 7 天。

### push 失敗時

工具先 push main，再打 tag 並 push tag。失敗時印出 `RELEASE STATE` 與恢復指令。不要重跑 `publish`，它會因為版號已存在或 commit 不是最新而停止。

1. main push 失敗：本機 main 多 1 個版號 commit，還沒有 tag。執行 `git push origin main`，再 `git tag -a vX.Y.Z -m vX.Y.Z <commit>`，再 `git push origin vX.Y.Z`。
2. tag push 失敗：main 已 push。執行 `git push origin vX.Y.Z`。
3. 之後執行 `python3 -I tools/release.py attach vX.Y.Z` 補附檔。

### CI 逾時、失敗或下載失敗時

`publish` 印出 `RELEASE STATE` 與原因，結束碼是 1。tag 已 push，Release 還沒有檔案。

1. CI 失敗：先修正 main 的問題。
2. 確認版號 commit 的 `build.yml` 成功。沒有成功時，執行 `gh workflow run build.yml --ref vX.Y.Z`，等它跑完。
3. 執行 `python3 -I tools/release.py attach vX.Y.Z`。它下載 CI 產物，補附到 Release。Release 還不存在時，它會建立。
4. artifact 過期（超過 7 天）時，重跑 `build.yml`，再執行 `attach`。

`attach` 對沒有 `v*` tag 觸發的舊 tag 不做事，只印 `files skipped`。

## 版號

（決定 220，2026-12-25）

1. 版號由 pm 決定，寫在 `docs/releases/next.md`。不問使用者，也不問唯讀分頁（決定 203）。
2. platform-merge 出版時照 `next.md` 的版號出。`next.md` 沒寫版號時，platform-merge 照第 3 點自己選，出版後通知 pm。
3. 選法：
   - PATCH：上次出版後只有修正（DEF-*、TD-*）與文件。
   - MINOR：有使用者看得到的新功能，例如新頁面、新的服務能力、新的登入方式。
   - MAJOR：保留給 1.0，由 lead 決定。
   - 有疑問時選 MINOR。
4. 出版後，changelog 與 backlog 的版本欄照現行規則由 pm 補。

## 查詢

| 想知道 | 指令 |
|---|---|
| 最新的正式 tag | `python3 -I tools/release.py status` |

## 規則

- `v*` tag 只由 `tools/release.py` 建立。agent 不手動建立、不刪除、不改 tag。
- GitHub Release 只由 release.py 建立。改 Release 內文要改 changelog，再由 platform 用 `gh release edit vX.Y.Z --notes-file` 同步。
- 試跑 release.py 時，設定 `RELEASE_PUBLISH=0`，在 repo 的 clone 上執行。這樣不會 push，也不會建立 Release。
- release.py 印出的訊息中，家目錄下的路徑一律寫成 `~/`。其他路徑照原樣寫。
