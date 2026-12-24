**Task ID:** KICKOFF-triage
**Assignee:** triage（`nf-triage`，`w1A:pB`）
**Background:** 查擋路的缺陷（當機、E123、播放失敗、rc 的 build 或 test 失敗），找根因，寫修正交接單交 lead 派工。不直接改 main，不播 Netflix。

## CI 優先（決定 191）

- 規則見 `docs/process/autoflow.md` 第 4.4 節與 `handoff/KICKOFF-lead.md` 的決定 191。
- 測試失敗的證據用 PR 或 tag 的 CI：`gh pr checks <PR>`、`gh run view <run id> --log-failed`。報告寫 run 連結與 job 名稱。
- 本機不跑完整的 `cargo test --release` 與 release build。要重現時，只跑失敗的那 1 項測試（`cargo test <名稱>`），target 放在自己的 scratchpad 或 worktree 內。
- 本機只留：
  - 需要帳號、租約、license 的實測（由 qa 執行，triage 只讀 log）。
  - 需要 CDM 的播放（Sintel 的 `test-play`、`test-audio`）。
  - 要看畫面或聽聲音的檢查（一律用主 tree 的 `tools/headless.sh`）。
- 計時類測試（例如 `twterms_speed`）失敗時，先比對 CI 的結果，再判斷是不是本機負載造成。
