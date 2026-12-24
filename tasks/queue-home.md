# home 佇列（`docs/process/autoflow.md` 第 2 節）

pm 維護排序。lead 建立初版（決定 184，2026-12-24）。win-lead 做完 1 項就接下一項，名額 4 個。

| 順序 | TaskID | 角色 | 狀態 | issue | 前提 |
|---|---|---|---|---|---|
| 1 | UX-CARD-ART 合併 main | swe | ready（PR #556 又和 main 衝突） | #552 | — |
| 2 | X1-windows-play 試驗 | win-lead | ready（Netflix 租約已發，home，到 12:20）。正式驗收等 0.19.0 最終 rc | #534 | — |
| 3 | DEF-WIN-SEEK-STALL | swe | 進行中 | #575 | — |
| 4 | TD-WIN-PLAYER-FOLLOWUP | swe | 進行中 | #576 | — |
| 5 | TD-WIN-PLAY-VERIFY | swe | 進行中 | #529 | — |
| 7 | X1-WIN-NF-TRACKS | win-lead | 需 lead：先由 win-lead 查 Windows 版 Netflix 字幕與音軌是空清單的原因，寫 `docs/triage/X1-WIN-NF-TRACKS.md`，不改程式 | 待開 | — |
| 8 | X1-WIN-PKG | swe | ready（pm 確認內文） | 待開 | X1-windows-ui 已合併 |
| — | X1-WIN-SL3000 | win-lead | 暫停：mfprobe 引擎錯誤 4。win-lead 把目前的結果寫進文件後停止，不再嘗試，等 lead 重新排 | — | — |
2026-12-24 pm：DEF-DSN-PASSWORD-LOGIN（#602）移到 `tasks/queue-local.md`（lead，home 佇列較滿）。第 9 項 TD-DSN-TOKEN-SELFWRITE 仍等它合併。
2026-12-24 pm：TD-DSN-TOKEN-SELFWRITE（#607）移到 `tasks/queue-local.md`（lead，基底 origin/main）。
