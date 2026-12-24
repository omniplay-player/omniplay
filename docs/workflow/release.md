# 出版

參考 oh-my-moda 的出版規則（`.claude/skills/oh-my-moda-workflow/reference/release.md`），改成本機版。rc 與正式版的執行檔由 GitHub Actions 建置，本機不 build、不 test（決定 191）。所有出版動作都用 `tools/release.py`，不要手動建立 release 分支或 tag。

## 自主出版（使用者要求，2026-12-14）

- 出版由 pm、platform、qa、lead 自己完成，不問使用者，也不等使用者手動確認 rc。
- `promote --check` 輸出 `PROMOTE READY`，platform 就執行 promote。
- 出版後，platform 通知 coordinator。coordinator 只告訴使用者結果：版號、GitHub Release 網址。
- 需要使用者帳號的驗收項目，不擋出版：
  - 可以用模擬或注入取代時，用模擬或注入驗收。
  - 不能取代時，判定為 Redo，寫進 changelog 的 `### 未通過驗收，待重做`。
- 較新的版號線已經包含較舊線的所有任務時，platform 用 `tools/release.py abandon` 放棄舊線，不必補出正式版。

## 名詞

| 名詞 | 意思 |
|---|---|
| 版號線 | 一個版號的出版範圍。功能版升 MINOR（`0.1.0`、`0.2.0`），hotfix 升 PATCH（`0.1.1`） |
| `release/vX.Y.0` | 功能版的 release 分支。從 main 切一次，之後不再從 main 重切 |
| `hotfix/vX.Y.Z` | hotfix 分支。從正式版 tag 建立 |
| 凍結 | 版號線第一次切分支後，不再收新功能。之後合入 main 的新任務屬於下一條線 |
| `vX.Y.Z-rc.N` | 候選版：CI 通過，已安裝到本機，等 qa 實測 |
| `vX.Y.Z` | 正式版：打在最新 rc 的同一個 commit 上 |
| 開放線 | main 上還沒切進任何版號線的任務 |

## 角色分工

| 角色 | 出版工作 |
|---|---|
| pm | 寫版號計畫 `docs/releases/next.md`、寫 `docs/changelog.md`、依 qa 結果判定 Done 或 Redo |
| platform | 執行 `tools/release.py` 的 cut、pick、revert、rc、promote，commit 出版報告 |
| qa | 用 rc 執行檔（`~/.local/bin/omniplay-rc`）實測，報告寫明版本 |
| triage | 處理 `handoff/RELEASE-fail-*-triage.md`（CI、build、test 失敗或 cherry-pick 衝突） |
| lead | 派修正任務。修正一律先進 main |

## 版號計畫（pm）

`docs/releases/next.md` 的格式：

```
**版本：** 0.1.0
**目標任務：** G3-VIDEO G3-SYNC G4-RENDER G5
**排除：** —
```

- `**版本：**` 是開放線下一個版號，第三碼必須是 0。
- `**目標任務：**` 是這一版要包含的任務。全部合併到 main 後，pm 通知 platform 切線。
- `**排除：**` 列出不出貨的任務 ID。切線時，release.py 在 release 分支上 revert 這些任務的合併。
- 計畫檔只由 pm 修改，改完要 commit 到 main。release.py 只讀主 tree 的檔案內容。

## 流程

```
main ──cut──> release/v0.1.0 ──rc──> v0.1.0-rc.1 ──qa 實測、pm 判定──> promote ──> v0.1.0
                  ^
                  └── pick（main 上的修正，cherry-pick -x）──> rc.2
```

### 1. 切線（platform）

1. 確認 `**目標任務：**` 的任務都已合併到 main。
2. 執行 `python3 -I tools/release.py cut X.Y.0`。
3. release.py 從 main 建立 `release/vX.Y.0` 與 worktree `../wt/release-vX.Y.0/netflix-linux-poc`，並 revert 排除的任務。
4. 切線後，這條線凍結。新任務照常合併到 main，屬於下一條線。pm 把 `**版本：**` 改成下一個 MINOR。

### 2. 出候選版（platform）

tag 只打在 CI 通過的 commit。`rc` 不等 CI，可以重複執行。

1. 執行 `python3 -I tools/release.py rc X.Y.Z`。
2. release.py 依 release 分支 head 的狀態做下列其中 1 項：

   | 狀態 | release.py 做的事 | exit code |
   |---|---|---|
   | head 還沒 push | push 分支，印 `CI 在 <sha> 上執行，通過後再執行 rc` | 2 |
   | CI 還沒開始或還在跑 | 印同樣的訊息 | 2 |
   | CI 失敗（`linux`、`arch`、`windows` 任何 1 個不是 success） | 寫 `handoff/RELEASE-fail-vX.Y.Z-rc.N-triage.md`，不打 tag | 1 |
   | 3 個 job 都是 success | 出 rc（第 4 點） | 0 |

3. exit code 是 2 時，platform 用通知等 CI，不輪詢：
   - 在背景執行 `gh run watch <run id>`（`run_in_background`）。指令結束後，再執行 `rc`。
   - 還沒有 run id 時，執行 1 次 `gh run list --commit <sha>` 取得。
   - 也可以在背景執行 `gh event listen`，等通知。
   - `hotfix/v*` 分支 push 後不會自動跑 CI。執行 release.py 印出的 `gh workflow run build.yml --ref <分支>`。
4. 出 rc 時，release.py 做下列動作：
   - 下載這個 commit 的 `omniplay-arch`，在本機執行 `--version`。commit 不同時停止，不打 tag。
   - 把執行檔裝到 `~/.local/opt/omniplay/vX.Y.Z-rc.N/`，並更新 `~/.local/bin/omniplay-rc`。
   - 安裝桌面項目與 6 個圖示（REQ-CLI-066）：`$XDG_DATA_HOME/applications/omniplay.desktop`、`$XDG_DATA_HOME/icons/hicolor/<N>x<N>/apps/omniplay.png`。沒有設 `XDG_DATA_HOME` 時用 `~/.local/share`。build 沒有這些檔時略過。promote 從 rc 的 commit 再安裝 1 次。
   - 打 tag `vX.Y.Z-rc.N`。
   - 寫出版報告 `docs/releases/vX.Y.Z-rc.N.md`，列出這個 rc 包含的任務。`build／test` 一行寫 `CI（run 連結）` 或 `本機建置（原因）`。
   - push tag，建立 GitHub prerelease，附上執行檔壓縮檔。
5. 只有下列 2 種情況可以用 `rc X.Y.Z --local-build`。release.py 在本機執行 `cargo build --release --locked --bins` 與 `cargo test --release --locked`，寫 log `docs/releases/vX.Y.Z-rc.N.log`。
   - CI 的執行檔在本機執行 `--version` 失敗（例如函式庫版本不合）。CI 仍要先通過。執行檔可以執行時，release.py 拒絕 `--local-build`。
   - 這個 commit 的 `build.yml` 沒有 `omniplay-arch`（`arch` job 加入之前切的舊線）。
6. CI 的 artifact 只保留 7 天。過期時執行 `gh run rerun <run id>`，通過後再執行 `rc`。
7. platform commit 出版報告（本機建置時加上 log），通知 qa 與 pm。

### 3. 修正候選版

1. 修正一律先進 main（lead 派 swe，照一般流程審查與合併）。
2. platform 執行 `python3 -I tools/release.py pick X.Y.Z <main 上的合併 sha>`，把修正 cherry-pick 到 release 分支。
3. 切線後才要排除的任務：platform 執行 `python3 -I tools/release.py revert X.Y.Z <合併 sha>`。
4. cherry-pick 衝突時，release.py 中止並回報。triage 決定處理方式。
5. 重出候選版：回到步驟 2，release.py 會打 `rc.N+1`。

### 4. 實測與判定（qa、pm）

1. qa 用 `~/.local/bin/omniplay-rc` 實測 rc 報告列出的每個任務。v0.3.x 的 hotfix 用 `nfview-rc`。
2. qa 在 `docs/qa/<TaskID>.md` 寫一行 `**版本：** vX.Y.Z-rc.N`，再寫結果。
3. pm 讀 qa 報告，在 backlog 判定 Done 或 Redo。
4. Redo 的任務不擋正式版。changelog 把它寫在 `### 未通過驗收，待重做` 小節，不寫成本版功能。

### 5. 正式版（platform）

1. pm 在 `docs/changelog.md` 寫 `## vX.Y.Z` 段落，commit 到 main。
2. platform 執行 `python3 -I tools/release.py promote X.Y.Z --check`，確認輸出 `PROMOTE READY`。
3. release.py 檢查下列條件，任一條不成立時輸出 `PROMOTE WAIT` 與原因：
   - 這一版有 rc。
   - 較舊的版號線都已經是正式版。正式版依版號順序打。
   - rc 報告列出的每個任務，backlog 狀態是 Done 或 Redo。
   - 每個任務的 qa 報告寫明最新 rc 的版本。對舊 rc 的判定不算。
   - changelog 有 `## vX.Y.Z` 段落。
4. 條件都成立時，執行 `python3 -I tools/release.py promote X.Y.Z`。release.py 在最新 rc 的同一個 commit 打 `vX.Y.Z`，push tag，建立 GitHub Release。Release 內文是 changelog 的段落。

### 6. Hotfix

1. 修正先進 main，並由 qa 驗收 Done。
2. platform 執行 `python3 -I tools/release.py hotfix X.Y.Z`，從正式版 `vX.Y.Z` 建立 `hotfix/vX.Y.(Z+1)`。
3. platform 執行 `pick`，再照步驟 2 到 5 出 rc 與正式版。

## 查詢

| 想知道 | 指令 |
|---|---|
| 各版號線、rc、開放線的任務 | `python3 -I tools/release.py status` |
| 能不能打正式版 | `python3 -I tools/release.py promote X.Y.Z --check` |

## 限制

- release 分支、hotfix 分支、`v*` tag 只由 `tools/release.py` 建立。agent 不手動建立、不刪除、不改 tag。
- GitHub Release 只由 release.py 建立。改 Release 內文要改 changelog，再由 platform 用 `gh release edit vX.Y.Z --notes-file` 同步。
- 試跑 release.py 時，設定 `RELEASE_PUBLISH=0` 與 `OMNIPLAY_RELEASE_ROOT=<暫存目錄>`（舊名稱 `NFPLAY_RELEASE_ROOT` 仍可用），在 repo 的 clone 上執行。這樣不會 push，也不會改到 `~/.local/bin`。`rc` 仍用 `gh` 讀 CI 的結果與下載 artifact。桌面項目裝到 `<暫存目錄>/share`。如果設了 `XDG_DATA_HOME`，改設成暫存目錄。

## 範圍檢查與報告路徑（DEF-RELEASE-RANGE）

- `status`、`cut`、`rc` 用最新的正式版 tag（base）算任務範圍。算之前，release.py 檢查 base 和範圍的終點有共同的歷史（`git merge-base`）。
- 沒有共同的歷史時，release.py 印 1 行 `RELEASE FAIL base vX.Y.Z shares no history with <rev>: local tags may be stale; run git fetch --force --tags origin`，exit code 是 1。原因通常是本機 tag 還是改寫前的舊歷史（決定 116 補充 9）。release.py 不自動修正 tag。
- `rc` 在 push 分支、下載與建置之前檢查。檢查失敗時，不打 tag、不安裝、不寫報告與 log。
- base 不是終點的祖先，但有共同的歷史時，照常計算。例如：有 pick 的正式版、hotfix 的正式版。
- rc 報告、build log 與 release.py 印出的訊息中，家目錄下的路徑一律寫成 `~/`。其他路徑照原樣寫。
- rc 報告的任務（DEF-RELEASE-TASKMAP）：next.md 版本表有該版的列時，`任務（next.md）` 一行是該列的任務。下面另列合併紀錄與 2 個差集，只供參考。沒有該列時，用合併紀錄。
