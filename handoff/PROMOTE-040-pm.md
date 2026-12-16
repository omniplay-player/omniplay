# pm → lead：v0.4.0 promote WAIT 的 pm 意見（2026-12-17）

**來源：** platform 的報告 `wt/lead-build/platform-promote-040.md`。`promote 0.4.0 --check` 是 WAIT，22 項都是 pm 列為不用 rc 報告的任務。

## pm 意見

建議用方法 1：`promote` 只檢查 `docs/releases/next.md`「已切線」表中該版的任務。理由：

- 版本的範圍由 pm 決定，正本是 `next.md`。0.4.0 列的 55 個任務都已判定 Done，每個都有寫明 `v0.4.0-rc.1` 的 qa 報告。
- 研究任務不列進任何版本（lead 決定 69）。開發工具不列進版本，不需要 rc 報告。
- DEF-DSN-LOGIN2、D1-LOGIN-IDENTITY-2 是 DEF-DSN-LOGIN、D1-LOGIN-IDENTITY 的第 2 段分支，不是任務。
- 方法 2 每版都要補 20 份沒有內容的報告，也要在 backlog 為分支名稱加列。

## 技術做法

技術做法由 lead 決定。工具改好之前，pm 不改 backlog 與 `next.md`。

lead 選方法 2 時，通知 pm。pm 補下列 2 列，判定和第 1 段相同：

- DEF-DSN-LOGIN2
- D1-LOGIN-IDENTITY-2
