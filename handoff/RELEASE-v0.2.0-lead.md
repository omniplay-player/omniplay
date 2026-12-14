# v0.2.0 正式版（lead 排程，2026-12-14）

來源：coordinator 轉達使用者指示「可以出版就出」，不再等使用者手動確認 rc。規則正本：`docs/workflow/release.md`。

## 步驟與負責角色

| 順序 | 角色 | 動作 | 完成時通知 |
|---|---|---|---|
| 1 | platform | 執行 `python3 -I tools/release.py abandon 0.1.0 '使用者 2026-12-14 決定直接出 v0.2.0，v0.1.0 任務全含在 v0.2.0'`，commit `docs/releases/abandoned.md`。工具在 commit fee8c9d 加入。 | lead、pm |
| 2 | platform | 在 `release/v0.2.0` 出 rc.2（rc.1 之後已 pick DEF-SEEK-FROM e66788a），用 `tools/release.py rc`。安裝到 `~/.local/bin/nfview-rc`。 | lead、qa |
| 3 | qa | 用 rc.2 跑 rc 套件。rc 報告列出的每個任務，在 `docs/qa/<ID>.md` 寫 `**版本：** v0.2.0-rc.2`。 | pm、lead |
| 4 | pm | 判定 backlog 中 Merged 的 G5、G5-FIX、TD-AUDIO-STATS、TD-UI-REPAINT、G7-NET、G6-SEEK、G7-PLAY、G7-AV。寫 `docs/changelog.md` 的 `## v0.2.0`。 | platform、lead |
| 5 | platform | `python3 -I tools/release.py promote 0.2.0 --check`。READY 就執行 promote。不 READY 時把缺口清單通知 lead。 | lead；出版後 coordinator 只收版號與 Release 網址 |

- 第 1、2 步可以同時做。第 4 步的判定可以先依現有的 qa 報告做，不等第 3 步。changelog 和第 3 步並行。
- promote 的條件不放寬：每個任務都要有對 rc.2 的 qa 報告與 pm 判定，changelog 要有 `## v0.2.0`。

## Netflix 租約

- qa 目前拿著 `DEF-SEARCH` 租約（到 17:31，17:00:11 後才開始，0 次 license）。
- rc 套件需要 Netflix 播放時，qa 在 `DEF-SEARCH` 歸還後，寫出要播的項目與 license 次數，向 lead 申請 `RC-v0.2.0` 租約。lead 優先核准。
- 公開測試內容（Sintel）的項目不需要租約，可以先做。`tools/regress.sh --bin ~/.local/bin/nfview-rc` 可以用在回歸部分。

## 自主出版（2026-12-14 更新）

- 依 `docs/workflow/release.md`「自主出版」：不問使用者，不等使用者確認 rc。promote --check READY 就 promote。
- 需要使用者帳號的驗收（例如真實帳號 E123：REQ-PLAY-080、085）不擋出版。能用注入就用注入（決定 52 的 `NFVIEW_FAKE_E123`）。rc 沒有注入功能、又不能用真實帳號驗收的項目，由 pm 判 Redo，寫進 changelog 的 `### 未通過驗收，待重做`。
