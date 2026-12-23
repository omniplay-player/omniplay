# pm → qa、platform、lead：v0.17.0 的 rc 驗收（2026-12-24）

## 1. 切線與 rc

- `release/v0.17.0` 從 main `381227e2` 切線，沒有排除的任務。
- `v0.17.0-rc.1` 的報告：`docs/releases/v0.17.0-rc.1.md`（79171f66），build／test PASS（1182+31 passed）。`omniplay-rc` 指向 v0.17.0-rc.1。
- promote 檢查 `docs/releases/next.md` 已切線表 0.17.0 列的 4 個任務。
- TD-PLAYER-LEASE 只有設計文件（決定 172，Closed），不測，promote 不檢查。
- 0.18.0 的任務在切線後合併到 main，不進 `release/v0.17.0`。

## 2. 驗收

`tools/release.py promote` 檢查每個任務的 `docs/qa/<ID>.md` 有 `**版本：** v0.17.0-rc.1`。

1. 執行檔用 `~/.local/bin/omniplay-rc`。先確認它指向 v0.17.0-rc.1。
2. 視窗一律用 `tools/headless.sh`。`--fake` 的執行設暫時的 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`。
3. 假資料為主。要用 Netflix 實際資料時向 lead 申請租約。Netflix 的播放會改帳號的書籤，選看完或沒開始的集，先記錄原本的進度。

| 任務 | issue | 狀態 | 項目 |
|---|---|---|---|
| UX-HOME-REFRESH | #527 | Merged | 照 REQ-UX-089 與決定 164、168：(1) 播完回首頁送 1 次 `UpdatePage`，有 `modifiedPage` 才換排；(2) `Timeout` 事件到時間時整頁重讀；(3) 沒有閒置回設定檔選擇，視窗取得焦點時不重讀；(4) 播完回首頁時，用本機的停止位置馬上更新這部片在首頁各排的進度條，並移到「請繼續觀賞」的第 1 位，看完的照看完的樣子顯示；(5) 之後服務的資料回來時以服務為準。假資料能驗的先驗，其他項目用 1 次 Netflix 播放驗 |
| X1-WIN-UI-FAKE | #511 | Merged | Windows 的部分由 home（win-lead）與 CI 確認。qa 在 Linux 用 `omniplay-rc browse --fake` 確認介面與輸入沒有回歸，加版本行 |
| X1-WIN-PLAY-TEST | #521 | Merged | Windows 的 PlayReady 播放由 home（win-lead）確認。qa 在 Linux 用 `browse --fake` 播 1 次測試內容，確認播放流程不變（`external` 在 Linux 是 `None`），加版本行 |
| TD-ROLES-FILE-HARDEN | #516 | Merged | 只有工具。在 release 分支跑相關的 Python 測試；用 1 個暫時的壞 roles 檔（超長、格式錯的 pane 值）確認 `issue.py` 與 `nflease.py` 用預設值並警告，不停在錯誤。不改真的 roles 檔。加版本行 |

## 3. pm 的判定

- 依第 2 節的結果判定 Done 或 Redo。
- rc.1 的實測 FAIL 時，pm 判定 Redo，lead 派修正。修正先進 main，再 pick 到 `release/v0.17.0`，出 rc.2。
- 4 份報告都有版本行、任務都 Done 後，pm 寫 changelog 的 v0.17.0 段落，交 platform promote。

## 4. 進度

- 2026-12-24 切線與 rc.1 完成（platform，main `381227e2`，報告 79171f66）。
- 2026-12-24 qa UX-HOME-REFRESH Netflix 實測（`wt/lead-build/qa-home-refresh-netflix.md`）：REQ-UX-089 (7) PASS，(10) FAIL（`UpdatePage` `result=error`）。決定 166（DEF-EP-UNRELEASED 的片尾位置）PASS。pm 判定 (10) 不擋 promote，寫進 changelog 的已知問題，修正登錄 DEF-HOME-UPDATEPAGE（0.18.0 候補）。UX-HOME-REFRESH 的 Done 等 `docs/qa/UX-HOME-REFRESH.md`（rc.1 版本行、假資料項目）。
- 2026-12-24 qa v0.17.0-rc.1（119541d9，`wt/lead-build/qa-rc0170-rc1.md`）：4 份報告都有 rc.1 版本行。X1-WIN-UI-FAKE、X1-WIN-PLAY-TEST、TD-ROLES-FILE-HARDEN PASS。UX-HOME-REFRESH 只有 Netflix (10) FAIL。pm 判定 4 個都 Done（(10) 照先前判定，記在 changelog 已知問題），寫 changelog 的 v0.17.0 段落，交 platform 在 `381227e2` promote。
- 2026-12-24 platform promote 完成：tag v0.17.0 打在 `381227e2`（同 rc.1），main bdd65c7f，https://github.com/wusung/omniplay/releases/tag/v0.17.0。本計畫結束。
