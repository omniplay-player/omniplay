**Task ID:** DEF-EXIT-SEGV
**Assignee:** triage（nf-triage，w1A:pB）
**Background:** `nfplay test-play`（Sintel 公開測試串流，mpv 播放）播完或按 q 結束時，程序 SIGSEGV 並留下 core dump。license release 不受影響，但這會讓 GUI 版結束流程不可靠。
**Scope:** 只調查，不改 main。需要 build 時自己建 worktree：`git -C /home/foxdie/Projects/netflix-linux-poc/netflix-linux-poc worktree add /home/foxdie/Projects/netflix-linux-poc/wt/DEF-EXIT-SEGV-triage/netflix-linux-poc -b DEF-EXIT-SEGV`，在那裡 build（不要在主 tree build，主 tree 的 target 給 platform 用）。
**Steps:**
1. Read /home/foxdie/Projects/netflix-linux-poc/netflix-linux-poc/AGENTS.md、/home/foxdie/Projects/netflix-linux-poc/netflix-linux-poc/src/player.rs、/home/foxdie/Projects/netflix-linux-poc/netflix-linux-poc/src/cdm.rs、/home/foxdie/Projects/netflix-linux-poc/netflix-linux-poc/cdm/shim.cpp。
2. 重現：在 worktree 執行 `cargo build --release && ./target/release/nfplay test-play`，按 q 結束。用 `coredumpctl list nfplay`、`coredumpctl info`、`coredumpctl debug`（gdb bt）取得 backtrace。
3. 找根因（例如 CDM 執行緒與 mpv 的終止順序、Host 物件釋放後 CDM 仍回呼、atexit 順序）。
4. 在 Reply 區寫：重現步驟、backtrace 重點、根因、建議修法（檔案與函式）、驗收條件。小修正可以直接在你的 worktree commit 當作建議。
5. 通知 lead：`herdr agent prompt w1A:p8 "DEF-EXIT-SEGV 調查完成，見 /home/foxdie/Projects/netflix-linux-poc/netflix-linux-poc/handoff/DEF-EXIT-SEGV.md"`。

## Reply
