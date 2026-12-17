**Task ID:** DEF-EXIT-SEGV
**Assignee:** triage（nf-triage，w1A:pB）
**Background:** `nfplay test-play`（Sintel 公開測試串流，mpv 播放）播完或按 q 結束時，程序 SIGSEGV 並留下 core dump。license release 不受影響，但這會讓 GUI 版結束流程不可靠。
**Scope:** 只調查，不改 main。需要 build 時自己建 worktree：`git -C ~/Projects/netflix-linux-poc/netflix-linux-poc worktree add ~/Projects/netflix-linux-poc/wt/DEF-EXIT-SEGV-triage/netflix-linux-poc -b DEF-EXIT-SEGV`，在那裡 build（不要在主 tree build，主 tree 的 target 給 platform 用）。
**Steps:**
1. Read ~/Projects/netflix-linux-poc/netflix-linux-poc/AGENTS.md、~/Projects/netflix-linux-poc/netflix-linux-poc/src/player.rs、~/Projects/netflix-linux-poc/netflix-linux-poc/src/cdm.rs、~/Projects/netflix-linux-poc/netflix-linux-poc/cdm/shim.cpp。
2. 重現：在 worktree 執行 `cargo build --release && ./target/release/nfplay test-play`，按 q 結束。用 `coredumpctl list nfplay`、`coredumpctl info`、`coredumpctl debug`（gdb bt）取得 backtrace。
3. 找根因（例如 CDM 執行緒與 mpv 的終止順序、Host 物件釋放後 CDM 仍回呼、atexit 順序）。
4. 在 Reply 區寫：重現步驟、backtrace 重點、根因、建議修法（檔案與函式）、驗收條件。小修正可以直接在你的 worktree commit 當作建議。
5. 通知 lead：`herdr agent prompt w1A:p8 "DEF-EXIT-SEGV 調查完成，見 ~/Projects/netflix-linux-poc/netflix-linux-poc/handoff/DEF-EXIT-SEGV.md"`。

## Reply

**狀態：** 根因確認，修正已 commit 在分支 `DEF-EXIT-SEGV`（commit `9a25925`，worktree `~/Projects/netflix-linux-poc/wt/DEF-EXIT-SEGV-triage/netflix-linux-poc`）。尚未合併。

### 重現

- 無頭短播（`vo=null ao=null length=2`）原始碼 8 次都 exit 0，沒有崩潰。原因見「根因」：時序窗口很窄。
- 用暫時的除錯 patch 把時序固定：main 回傳後，CDM 執行緒等 δ 微秒再 destroy。結果（未 commit 這個 patch）：

| δ (µs) | 0 | 200 | 500 | 1000 | 2000 | 4000 |
|---|---|---|---|---|---|---|
| 修正前 exit | 139 | 139 | 139 | 139 | 139 | 0 |
| 修正後 exit | 0 | 0 | 0 | 0 | 0 | — |

- 修正前的 core（pid 30552）stack 位址與原本 3 個 core（13925、62195、64373）相同。

### Backtrace 重點（3 個原始 core 都一樣）

- 崩潰執行緒：CDM 執行緒。`nf_cdm_destroy` → `libwidevinecdm.so +0xfb65f8 → +0x101f270 → +0x1033482 → +0x1033575`。SIGSEGV，si_code SI_KERNEL。
- main 執行緒：同時在 `exit()` 內，跑 `_dl_fini` / `__cxa_finalize`（libmpv、libglslang、libgcc_s 的 static destructor）。

### 根因

- `player::spawn_cdm` 的 CDM 執行緒是 detached，沒有人 join。
- 它只在 channel `Disconnected` 時離開迴圈，接著 `deinit_video` 與 `Drop for Cdm` → `nf_cdm_destroy`。
- `Disconnected` 要等所有 `CdmHandle` clone 釋放。stream 執行緒（`s_open` 產生）持有 clone，mpv 關串流後約 380 ms 才結束。
- 這時 main 已經回傳並進入 `exit()`。libwidevinecdm 的 static 物件在 `exit()` 中解構，CDM 執行緒同時呼叫 `Destroy()` 存取這些物件，造成 SIGSEGV。
- 如果 main 先結束完，程序直接消失，不崩潰。所以結果看時序：播完或按 q 時偶發，無頭短播通常不出現。
- 與 mpv 終止順序、Host 回呼無關。license release 走 MSL，不受影響。

### 修法（已 commit）

- `src/player.rs`：`CdmHandle` 改成 `{ tx, thread: Arc<Mutex<Option<JoinHandle>>> }`。新增 `Req::Shutdown` 與 `CdmHandle::shutdown()`：送 Shutdown，CDM 執行緒跳出迴圈並 destroy，呼叫端 join。重複呼叫無作用。之後其他 clone 呼叫會得到 "CDM thread gone"。
- `src/bin/nfplay.rs` `test_play`：`play(h.clone(), …)` 後呼叫 `h.shutdown()`。
- `src/netflix.rs` `play`：license release 之後呼叫 `h.shutdown()`。`probe`：拿到 manifest 後立刻 `h.shutdown()`。
- GUI（nfview）用到 `spawn_cdm` 時，結束流程也要在 main 回傳前呼叫 `shutdown()`。建議寫進 G 系列交接單。

### 驗證輸出

```
$ cargo build --release
    Finished `release` profile [optimized] target(s) in 3.92s
$ cargo test --release
test result: ok. 0 passed; 0 failed; ...（4 個 target 都是 0 個測試）
$ ./target/release/nfplay test-play vo=null ao=null length=2   # 3 次
run1 exit=0 / run2 exit=0 / run3 exit=0
$ NFPLAY_CDM_DECODE=1 ./target/release/nfplay test-play vo=null ao=null length=2
cdmdecode exit=0
$ git log -1 --stat
9a25925 DEF-EXIT-SEGV: join CDM thread before exit (CdmHandle::shutdown)
 src/bin/nfplay.rs |  4 +++-
 src/netflix.rs    |  6 ++++--
 src/player.rs     | 26 +++++++++++++++++++++-----
```

除錯 patch 的時序輸出（修正後）：`play return → cdm destroy start → cdm destroy end → main return`，5 次順序都相同。

### 驗收條件（建議）

1. `nfplay test-play` 用 vo=gpu 播到結束，或中途按 q，各 5 次。exit code 都是 0，`coredumpctl list nfplay` 沒有新項目。（我沒有跑 vo=gpu：會開視窗，使用者已拒絕。由 lead 實測。）
2. `nfplay play <Netflix id>` 按 q 結束：印出 `license released`，exit 0，沒有新 core。（Netflix 實測只由 lead 執行。）

### 未處理

- stream 執行緒（`s_open`）仍是 detached。目前不碰 CDM 函式庫，不會造成這個崩潰。GUI 若要乾淨結束，之後可以考慮一併 join。
