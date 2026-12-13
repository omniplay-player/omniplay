# AGENTS：多 agent 分工規則

本專案用 herdr 多 tab 讓多個 Claude Code agent 分工開發。分工方式參考 oh-my-moda，簡化成本機版。

本機版沒有 GitHub remote 與 CI。build 與測試由 swe 在自己的 worktree 執行。合併由 lead 執行。

## 角色

| 角色 | 位置 | 做 | 不做 |
|---|---|---|---|
| lead | herdr workspace `w1A`，pane `w1A:p2`（本 session） | 技術決策、拆任務、建 worktree、寫交接單、開 tab、合併到 main、Netflix 實測 | 不在 swe 的 worktree 改檔 |
| swe-N | 臨時 tab `swe-N`，cwd 是自己的 worktree | 在自己的 worktree 改 code、build、跑測試、commit、回報 | 不碰主 tree、不合併、不播 Netflix |
| review | 臨時 tab `review` | 只讀審查一個分支的 diff，判定寫回交接單 | 不改程式碼、不合併 |

- swe 同時最多 3 個。N 全域遞增，不重用。
- 一個 swe 同一時間只做一個 Task ID。

## 流程

1. lead 在 `docs/gui/plan.md` 選一個里程碑，拆成任務。任務 ID 格式：`<里程碑>-<名稱>`，例如 `G3-VIDEO`。
2. lead 從 main 建 worktree：`git worktree add ../wt/<TaskID>-swe-N/netflix-linux-poc -b <TaskID>`。
3. lead 寫交接單 `handoff/<TaskID>.md`（主 tree，絕對路徑）。
4. lead 開 tab：`herdr tab create --workspace w1A --label swe-N --cwd <worktree>`。
   - 啟動：`herdr agent start <名稱> --kind claude --pane <pane>`。名稱和其他 workspace 重複時，改用 `nf-swe-N`。
   - 新 worktree 第一次啟動會出現信任資料夾的確認畫面。送 `down`、`enter` 選 Yes。
   - 派工：`herdr agent prompt <pane> "請執行 <交接單絕對路徑>"`。
5. swe 完成後，在交接單 Reply 區寫結果，用 `herdr agent prompt w1A:p2 "<TaskID> 完成，見 <交接單絕對路徑>"` 通知 lead。
6. lead 開 review tab 審查。判定 PASS 時，lead 在主 tree 執行 `git merge --no-ff <TaskID>`，再 build 一次確認。判定 FAIL 時，lead 把 FAIL 理由附在交接單，送回原 swe 修正。
7. 合併後，lead 關 swe tab，刪除 worktree（分支保留）。

## 交接單範本

```
**Task ID:** <ID>
**Assignee:** swe-N
**Worktree:** <絕對路徑>（分支 <ID>）
**Background:** <脈絡>
**Scope:** <可以改的檔案>
**Acceptance Criteria:** <可量測條件>
**Steps:** 編號步驟
**一行試播：** <lead 與使用者用來驗證的一行指令>

## Reply
```

## 程式碼結構：一個功能一個檔

目的：多個 swe 並行時不改到同一個檔。

- 新增 nfview 指令：新增 `src/bin/nfview/commands/<名稱>.rs`，再在 `commands/mod.rs` 的清單加一行，依字母序插入。
- 新增模組：新增 `src/<名稱>.rs`，在 `src/lib.rs` 加一行 `pub mod`，依字母序插入。
- lead 在派工前先建好空檔與清單項目。swe 只改交接單 Scope 列出的檔案。
- 要改 Scope 以外的檔案時，先在 Reply 區說明理由並通知 lead，不要自己改。
- 新增相依套件時，在 Reply 區列出套件名稱與版本。

## 硬界線（沿用 `docs/player/spec.md`、`docs/gui/spec.md`）

- 不取出、不印出、不儲存內容金鑰。
- 影片只走 CDM `DecryptAndDecodeFrame`。不嘗試讓 CDM 只解密 Netflix 影片，不繞過 license 規則。
- 解碼後的畫面與解密後的音訊只留在本程序記憶體中。不寫檔，不經管線送到其他程序。
- 不讀取、不印出 `~/.config/nfplay/` 的內容（cookie、MSL 金鑰）。
- 測試只用公開測試內容（`src/testcontent.rs` 的 Sintel）。Netflix 實測只由 lead 執行，因為未釋放的 license 會占住播放名額（E123）。
- 介面不使用 Netflix 的商標、logo 與品牌配色。

## 執行紀律

- 宣稱完成時，附上真實的指令輸出：`git log -1 --stat`、`cargo build` 結果、測試輸出。
- 數字（時間、CPU、記憶體、樣本數）從指令輸出複製，不估計。
- commit 只提交自己改的檔案：`git commit -m "<TaskID>: <說明>" -- <檔案>`。不用 `git add -A`。
- 禁止的 git 操作：`reset --hard`、`clean`、`stash`、`push`、改寫歷史、刪除分支或 tag。
- 交接單不清楚時，在 Reply 區寫 `Needs Clarification` 並列出缺少的資訊，再通知 lead。不要猜。
- 效能量測用 `tools/measure.sh`，pattern 用 `^` 開頭，例如 `'^\./target/release/nfview test-video'`。
